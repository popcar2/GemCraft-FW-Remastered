//! gcfw-recomp patch: the window's pictures are shown through a DXGI flip
//! swap chain instead of SwapBuffers.
//!
//! OpenGL's own swap copies each picture into the desktop, which Windows then
//! puts together at one rate for all screens. On a second screen, or one
//! that another GPU drives (laptops), many pictures never got there, and none
//! beyond the main screen's rate: 60 Hz beside a 60 Hz monitor on a 165 Hz
//! screen, whatever was drawn. Pictures of a flip swap chain are handed over
//! whole, and those of a fullscreen window go straight to their screen, at
//! its own rate.
//!
//! OpenGL draws into a framebuffer of ours (`framebuffer`), which stands for
//! the window's. It is copied to a texture shared with Direct3D
//! (WGL_NV_DX_interop2, which NVIDIA, AMD and Intel drivers have) and from
//! there to the swap chain. Where that is not possible (Wine), `new` gives
//! None and SwapBuffers is used, as with GCFW_NO_FLIP=1 (for tests).
#![allow(non_snake_case)]

use std::{
    ptr::{null, null_mut},
    time::{Duration, Instant},
};

use winapi::{
    ctypes::c_void,
    shared::{
        dxgi::*, dxgi1_2::*, dxgi1_3::*, dxgi1_5::*, dxgiformat::DXGI_FORMAT_R8G8B8A8_UNORM, dxgitype::*, minwindef::*, windef::HWND,
        winerror::*,
    },
    um::{d3d11::*, d3dcommon::*, handleapi::CloseHandle, synchapi::WaitForSingleObject, unknwnbase::IUnknown, winnt::HANDLE},
    Interface,
};

use super::super::gl::*;

/// The LUID of the GPU the context runs on (GL_EXT_memory_object_win32).
const GL_DEVICE_LUID_EXT: GLenum = 0x9599;
const WGL_ACCESS_WRITE_DISCARD_NV: GLenum = 0x0002;
/// (dxgi.h; winapi lacks them)
const DXGI_MWA_NO_WINDOW_CHANGES: UINT = 1;
const DXGI_MWA_NO_ALT_ENTER: UINT = 2;
/// Pictures handed over and not yet shown: more would only add delay.
const WAITING: UINT = 1;

/// A COM object, released when dropped.
struct Com<T: Interface>(*mut T);

impl<T: Interface> Com<T> {
    /// The object that `f` creates or finds.
    unsafe fn get(f: impl FnOnce(*mut *mut c_void) -> HRESULT) -> Option<Com<T>> {
        let mut p = null_mut();
        (SUCCEEDED(f(&mut p)) && !p.is_null()).then_some(Com(p as *mut T))
    }

    unsafe fn cast<U: Interface>(&self) -> Option<Com<U>> {
        Com::get(|p| (*(self.0 as *mut IUnknown)).QueryInterface(&U::uuidof(), p))
    }
}

impl<T: Interface> std::ops::Deref for Com<T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SAFETY: not null (see `get`), and alive until it is dropped
        unsafe { &*self.0 }
    }
}

impl<T: Interface> Drop for Com<T> {
    fn drop(&mut self) {
        unsafe { (*(self.0 as *mut IUnknown)).Release() };
    }
}

/// The functions of WGL_NV_DX_interop2.
#[derive(Clone, Copy)]
struct Interop {
    open: unsafe extern "system" fn(*mut c_void) -> HANDLE,
    close: unsafe extern "system" fn(HANDLE) -> BOOL,
    register: unsafe extern "system" fn(HANDLE, *mut c_void, GLuint, GLenum, GLenum) -> HANDLE,
    unregister: unsafe extern "system" fn(HANDLE, HANDLE) -> BOOL,
    lock: unsafe extern "system" fn(HANDLE, GLint, *mut HANDLE) -> BOOL,
    unlock: unsafe extern "system" fn(HANDLE, GLint, *mut HANDLE) -> BOOL,
}

/// A Direct3D device on OpenGL's GPU, open to OpenGL.
struct Device {
    interop: Interop,
    gl: HANDLE,
    context: Com<ID3D11DeviceContext>,
    d3d: Com<ID3D11Device>,
}

impl Device {
    unsafe fn new(interop: Interop, adapter: &Com<IDXGIAdapter1>) -> Option<Device> {
        let mut context = null_mut();
        let d3d = Com::<ID3D11Device>::get(|p| {
            D3D11CreateDevice(
                adapter.0 as *mut IDXGIAdapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                null_mut(),
                0,
                null(),
                0,
                D3D11_SDK_VERSION,
                p as *mut *mut ID3D11Device,
                null_mut(),
                &mut context,
            )
        })?;
        let context = Com(context);
        let gl = (interop.open)(d3d.0 as *mut c_void);
        (!gl.is_null()).then_some(Device { interop, gl, context, d3d })
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe { (self.interop.close)(self.gl) };
    }
}

/// The texture that OpenGL and Direct3D share.
struct Shared {
    interop: Interop,
    device: HANDLE,
    object: HANDLE,
    tex: GLuint,
    fbo: GLuint,
    d3d: Com<ID3D11Texture2D>,
}

impl Shared {
    unsafe fn new(d: &Device, (w, h): (i32, i32)) -> Option<Shared> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w as UINT,
            Height: h as UINT,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_RENDER_TARGET,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let d3d = Com::<ID3D11Texture2D>::get(|p| d.d3d.CreateTexture2D(&desc, null(), p as *mut *mut ID3D11Texture2D))?;
        let (mut tex, mut fbo) = (0, 0);
        glGenTextures(1, &mut tex);
        glGenFramebuffers(1, &mut fbo);
        let object = (d.interop.register)(d.gl, d3d.0 as *mut c_void, tex, GL_TEXTURE_2D, WGL_ACCESS_WRITE_DISCARD_NV);
        let mut s = Shared { interop: d.interop, device: d.gl, object, tex, fbo, d3d };
        let ok = !object.is_null()
            && s.locked(|s| {
                glBindFramebuffer(GL_FRAMEBUFFER, s.fbo);
                glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, s.tex, 0);
                glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE
            }) == Some(true);
        ok.then_some(s)
    }

    /// Run `f` while the texture is OpenGL's.
    unsafe fn locked<R>(&mut self, f: impl FnOnce(&Shared) -> R) -> Option<R> {
        if (self.interop.lock)(self.device, 1, &mut self.object) == 0 {
            return None;
        }
        let r = f(self);
        ((self.interop.unlock)(self.device, 1, &mut self.object) != 0).then_some(r)
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        unsafe {
            if !self.object.is_null() {
                (self.interop.unregister)(self.device, self.object);
            }
            glDeleteFramebuffers(1, &self.fbo);
            glDeleteTextures(1, &self.tex);
        }
    }
}

/// The Direct3D side (fields are dropped in this order).
struct Chain {
    shared: Shared,
    swap: Com<IDXGISwapChain2>,
    /// signalled when the swap chain takes another picture
    ready: HANDLE,
    /// DXGI_SWAP_CHAIN_FLAG_*
    flags: UINT,
    device: Device,
}

impl Chain {
    unsafe fn new(interop: Interop, wnd: HWND, size: (i32, i32)) -> Option<Chain> {
        let factory = Com::<IDXGIFactory2>::get(|p| CreateDXGIFactory1(&IDXGIFactory2::uuidof(), p))?;
        let luid = gl_luid();
        let (device, shared) = (0..)
            .map_while(|i| Com::<IDXGIAdapter1>::get(|p| factory.EnumAdapters1(i, p as *mut *mut IDXGIAdapter1)))
            .filter(|a| {
                let mut d: DXGI_ADAPTER_DESC1 = std::mem::zeroed();
                let known = SUCCEEDED(a.GetDesc1(&mut d)) && d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE == 0;
                let id = (d.AdapterLuid.LowPart as u64) | (d.AdapterLuid.HighPart as u32 as u64) << 32;
                known && luid.map_or(true, |l| l == id)
            })
            .find_map(|a| {
                let d = Device::new(interop, &a)?;
                let s = Shared::new(&d, size)?;
                Some((d, s))
            })?;
        // without vsync, pictures are shown at once, even in the middle of a
        // refresh, where Windows can (10 and later)
        let mut tearing: BOOL = FALSE;
        if let Some(f) = factory.cast::<IDXGIFactory5>() {
            let size = std::mem::size_of::<BOOL>() as UINT;
            if FAILED(f.CheckFeatureSupport(DXGI_FEATURE_PRESENT_ALLOW_TEARING, &mut tearing as *mut BOOL as *mut c_void, size)) {
                tearing = FALSE;
            }
        }
        let flags = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT
            | if tearing != FALSE { DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING } else { 0 };
        // last: once a window has had one, SwapBuffers does not work on it
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: size.0 as UINT,
            Height: size.1 as UINT,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            Stereo: FALSE,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            // one shown, one to be shown next, one to draw: with two,
            // pictures that need not wait for the screen would
            BufferCount: 3,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            Flags: flags,
        };
        let swap = Com::<IDXGISwapChain1>::get(|p| {
            factory.CreateSwapChainForHwnd(device.d3d.0 as *mut IUnknown, wnd, &desc, null(), null_mut(), p as *mut *mut IDXGISwapChain1)
        })?;
        // Alt+Enter is the program's
        factory.MakeWindowAssociation(wnd, DXGI_MWA_NO_WINDOW_CHANGES | DXGI_MWA_NO_ALT_ENTER);
        let swap = swap.cast::<IDXGISwapChain2>()?;
        swap.SetMaximumFrameLatency(WAITING);
        let ready = swap.GetFrameLatencyWaitableObject();
        Some(Chain { shared, swap, ready, flags, device })
    }

    unsafe fn resize(&mut self, size: (i32, i32)) -> bool {
        let Some(shared) = Shared::new(&self.device, size) else { return false };
        self.shared = shared;
        SUCCEEDED(self.swap.ResizeBuffers(0, size.0 as UINT, size.1 as UINT, DXGI_FORMAT_R8G8B8A8_UNORM, self.flags))
    }

    /// Show what is in the framebuffer `from`. False when the device is gone.
    unsafe fn present(&mut self, from: GLuint, (w, h): (i32, i32), interval: UINT) -> bool {
        let copied = self.shared.locked(|s| {
            glBindFramebuffer(GL_READ_FRAMEBUFFER, from);
            glBindFramebuffer(GL_DRAW_FRAMEBUFFER, s.fbo);
            glDisable(GL_SCISSOR_TEST);
            // OpenGL's rows go up, Direct3D's go down
            glBlitFramebuffer(0, 0, w, h, 0, h, w, 0, GL_COLOR_BUFFER_BIT, GL_NEAREST);
        });
        let Some(back) = Com::<ID3D11Texture2D>::get(|p| self.swap.GetBuffer(0, &ID3D11Texture2D::uuidof(), p)) else { return false };
        self.device.context.CopyResource(back.0 as *mut ID3D11Resource, self.shared.d3d.0 as *mut ID3D11Resource);
        drop(back);
        let at_once = interval == 0 && self.flags & DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING != 0;
        if copied.is_none() || FAILED(self.swap.Present(interval, if at_once { DXGI_PRESENT_ALLOW_TEARING } else { 0 })) {
            return false;
        }
        if interval > 0 && !self.ready.is_null() {
            // here, before the next picture's input is read (a time limit:
            // a screen that was switched off shows nothing)
            WaitForSingleObject(self.ready, 100);
        }
        true
    }
}

impl Drop for Chain {
    fn drop(&mut self) {
        if !self.ready.is_null() {
            unsafe { CloseHandle(self.ready) };
        }
    }
}

/// The GPU that OpenGL runs on, if the driver tells.
unsafe fn gl_luid() -> Option<u64> {
    type GetUnsignedBytev = unsafe extern "system" fn(GLenum, *mut u8);
    let mut n = 0;
    glGetIntegerv(GL_NUM_EXTENSIONS, &mut n);
    let has = (0..n as GLuint).any(|i| {
        let p = glGetStringi(GL_EXTENSIONS, i);
        !p.is_null() && std::ffi::CStr::from_ptr(p as *const _).to_bytes() == b"GL_EXT_memory_object_win32"
    });
    let get = has.then(|| winapi::um::wingdi::wglGetProcAddress(b"glGetUnsignedBytevEXT\0".as_ptr() as *const _)).filter(|p| !p.is_null())?;
    let get: GetUnsignedBytev = std::mem::transmute(get);
    let mut id = [0u8; 8];
    get(GL_DEVICE_LUID_EXT, id.as_mut_ptr());
    Some(u64::from_le_bytes(id)).filter(|&l| l != 0)
}

/// Shows an OpenGL window's pictures through a flip swap chain.
pub struct Flip {
    interop: Interop,
    wnd: HWND,
    /// None: the device was lost (a driver was updated); tried again
    chain: Option<Chain>,
    tried: Instant,
    /// what stands for the window's own framebuffer
    fbo: GLuint,
    color: GLuint,
    size: (i32, i32),
}

impl Flip {
    /// For the window whose OpenGL context is current; `address` finds WGL
    /// functions of WGL_NV_DX_interop2, which the driver must have.
    pub unsafe fn new(wnd: HWND, size: (i32, i32), address: impl Fn(&[u8]) -> PROC) -> Option<Flip> {
        if std::env::var_os("GCFW_NO_FLIP").is_some() {
            return None;
        }
        let f = |name: &[u8]| Some(address(name)).filter(|p| !p.is_null());
        // (the functions have these signatures in the extension)
        let interop = Interop {
            open: std::mem::transmute(f(b"wglDXOpenDeviceNV\0")?),
            close: std::mem::transmute(f(b"wglDXCloseDeviceNV\0")?),
            register: std::mem::transmute(f(b"wglDXRegisterObjectNV\0")?),
            unregister: std::mem::transmute(f(b"wglDXUnregisterObjectNV\0")?),
            lock: std::mem::transmute(f(b"wglDXLockObjectsNV\0")?),
            unlock: std::mem::transmute(f(b"wglDXUnlockObjectsNV\0")?),
        };
        let (mut fbo, mut color) = (0, 0);
        glGenFramebuffers(1, &mut fbo);
        glGenRenderbuffers(1, &mut color);
        let mut s = Flip { interop, wnd, chain: None, tried: Instant::now(), fbo, color, size };
        s.storage();
        glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, color);
        let ok = glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE;
        s.chain = if ok { Chain::new(interop, wnd, size) } else { None };
        // (this one stays bound: it is the window's from now on)
        glBindFramebuffer(GL_FRAMEBUFFER, if s.chain.is_some() { fbo } else { 0 });
        s.chain.is_some().then_some(s)
    }

    /// The framebuffer to draw the window's pictures into.
    pub fn framebuffer(&self) -> GLuint {
        self.fbo
    }

    unsafe fn storage(&self) {
        glBindRenderbuffer(GL_RENDERBUFFER, self.color);
        glRenderbufferStorage(GL_RENDERBUFFER, GL_RGBA8, self.size.0, self.size.1);
        glBindFramebuffer(GL_FRAMEBUFFER, self.fbo);
    }

    /// The window has another size.
    pub unsafe fn resize(&mut self, size: (i32, i32)) {
        if size == self.size {
            return;
        }
        self.size = size;
        self.storage();
        if self.chain.as_mut().is_some_and(|c| !c.resize(size)) {
            self.lose();
        }
        glBindFramebuffer(GL_FRAMEBUFFER, self.fbo);
    }

    /// Show the picture drawn, `interval` refreshes after the last one (0:
    /// at once), and wait until there is room for the next.
    pub unsafe fn present(&mut self, interval: i32) {
        if self.chain.is_none() && self.tried.elapsed() > Duration::from_secs(1) {
            self.tried = Instant::now();
            self.chain = Chain::new(self.interop, self.wnd, self.size);
        }
        let (fbo, size) = (self.fbo, self.size);
        if self.chain.as_mut().is_some_and(|c| !c.present(fbo, size, interval.max(0) as UINT)) {
            self.lose();
        }
        glBindFramebuffer(GL_FRAMEBUFFER, self.fbo);
    }

    fn lose(&mut self) {
        eprintln!("[window] the Direct3D device was lost: making a new one");
        self.chain = None;
        self.tried = Instant::now();
    }
}

impl Drop for Flip {
    fn drop(&mut self) {
        self.chain = None;
        unsafe {
            glBindFramebuffer(GL_FRAMEBUFFER, 0);
            glDeleteFramebuffers(1, &self.fbo);
            glDeleteRenderbuffers(1, &self.color);
        }
    }
}
