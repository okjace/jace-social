//! Screen sharing: pictures of your screen, about 15 a second.
//!
//! Linux: the desktop portal asks which screen or window to share (every desktop: GNOME, KDE,
//! wlroots, X11), then PipeWire brings the frames. libpipewire is loaded only when you share, so
//! the app runs without it. Windows and macOS: the main screen, through xcap.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Each frame: bytes (4 a pixel), width, height, bytes a row, and whether they're R,G,B (else B,G,R).
pub type OnFrame = Box<dyn FnMut(&[u8], usize, usize, usize, bool) + Send>;

pub struct Capture {
    stop: Arc<AtomicBool>,
    #[cfg(target_os = "linux")]
    _linux: linux::Running,
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Capture {
    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

#[cfg(not(target_os = "linux"))]
pub async fn start(mut on_frame: OnFrame) -> Result<Capture, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let s2 = stop.clone();
    let (tx, rx) = tokio::sync::oneshot::channel::<Result<(), String>>();
    std::thread::Builder::new()
        .name("screen-capture".into())
        .spawn(move || {
            let monitors = match xcap::Monitor::all() {
                Ok(m) if !m.is_empty() => m,
                _ => {
                    let _ = tx.send(Err("Couldn't find a screen to share".into()));
                    return;
                }
            };
            let m = monitors.iter().find(|m| m.is_primary().unwrap_or(false)).unwrap_or(&monitors[0]).clone();
            // the first picture tells us whether we're allowed (macOS asks for Screen Recording)
            match m.capture_image() {
                Ok(_) => {
                    let _ = tx.send(Ok(()));
                }
                Err(e) => {
                    let _ = tx.send(Err(format!("Couldn't capture your screen ({e}). On a Mac, allow Jace Social in System Settings → Privacy & Security → Screen Recording.")));
                    return;
                }
            }
            let frame = std::time::Duration::from_millis(66);
            while !s2.load(Ordering::Relaxed) {
                let t = std::time::Instant::now();
                if let Ok(img) = m.capture_image() {
                    let (w, h) = (img.width() as usize, img.height() as usize);
                    on_frame(img.as_raw(), w, h, w * 4, true);
                }
                if let Some(rest) = frame.checked_sub(t.elapsed()) {
                    std::thread::sleep(rest);
                }
            }
        })
        .map_err(|e| e.to_string())?;
    rx.await.map_err(|_| "Couldn't start sharing".to_string())??;
    Ok(Capture { stop })
}

#[cfg(target_os = "linux")]
pub async fn start(on_frame: OnFrame) -> Result<Capture, String> {
    use ashpd::desktop::PersistMode;
    use ashpd::desktop::screencast::{CursorMode, Screencast, SelectSourcesOptions, SourceType};
    use std::os::fd::IntoRawFd;

    let fail = |e: ashpd::Error| match e {
        ashpd::Error::Response(_) => "Screen sharing was cancelled".to_string(),
        e => format!("Couldn't share your screen: {e}"),
    };
    let proxy = Screencast::new().await.map_err(|e| format!("Screen sharing needs the desktop portal (xdg-desktop-portal): {e}"))?;
    let session = proxy.create_session(Default::default()).await.map_err(fail)?;
    let cursor = if proxy.available_cursor_modes().await.map(|m| m.contains(CursorMode::EMBEDDED)).unwrap_or(false) { CursorMode::EMBEDDED } else { CursorMode::HIDDEN };
    proxy
        .select_sources(&session, SelectSourcesOptions::default().set_cursor_mode(cursor).set_sources(SourceType::MONITOR | SourceType::WINDOW).set_multiple(false).set_persist_mode(PersistMode::DoNot))
        .await
        .map_err(fail)?;
    let streams = proxy.start(&session, None, Default::default()).await.map_err(fail)?.response().map_err(fail)?;
    let Some(stream) = streams.streams().first() else { return Err("Nothing was picked to share".into()) };
    let node = stream.pipe_wire_node_id();
    let fd = proxy.open_pipe_wire_remote(&session, Default::default()).await.map_err(fail)?;
    let stop = Arc::new(AtomicBool::new(false));
    let running = linux::run(fd.into_raw_fd(), node, on_frame, stop.clone())?;
    // the portal session stays open while we share; closing it stops the stream
    let s2 = stop.clone();
    tokio::spawn(async move {
        while !s2.load(Ordering::Relaxed) {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
        let _ = session.close().await;
        drop(proxy);
    });
    Ok(Capture { stop, _linux: running })
}

#[cfg(target_os = "linux")]
mod linux {
    //! Just enough of PipeWire, by hand (its headers are mostly inline functions, and binding
    //! them would need clang at build time): a stream on the portal's remote, BGRx/RGBx frames.
    use super::OnFrame;
    use std::ffi::{CString, c_char, c_int, c_void};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[repr(C)]
    struct SpaList {
        next: *mut SpaList,
        prev: *mut SpaList,
    }
    #[repr(C)]
    struct SpaCallbacks {
        funcs: *const c_void,
        data: *mut c_void,
    }
    #[repr(C)]
    struct SpaHook {
        link: SpaList,
        cb: SpaCallbacks,
        removed: *const c_void,
        priv_: *mut c_void,
    }
    #[repr(C)]
    struct StreamEvents {
        version: u32,
        destroy: *const c_void,
        state_changed: Option<unsafe extern "C" fn(*mut c_void, c_int, c_int, *const c_char)>,
        control_info: *const c_void,
        io_changed: *const c_void,
        param_changed: Option<unsafe extern "C" fn(*mut c_void, u32, *const u8)>,
        add_buffer: *const c_void,
        remove_buffer: *const c_void,
        process: Option<unsafe extern "C" fn(*mut c_void)>,
        drained: *const c_void,
        command: *const c_void,
        trigger_done: *const c_void,
    }
    #[repr(C)]
    struct PwBuffer {
        buffer: *mut SpaBuffer,
        user_data: *mut c_void,
        size: u64,
        requested: u64,
        time: u64,
    }
    #[repr(C)]
    struct SpaBuffer {
        n_metas: u32,
        n_datas: u32,
        metas: *mut c_void,
        datas: *mut SpaData,
    }
    #[repr(C)]
    struct SpaData {
        type_: u32,
        flags: u32,
        fd: i64,
        mapoffset: u32,
        maxsize: u32,
        data: *mut c_void,
        chunk: *mut SpaChunk,
    }
    #[repr(C)]
    struct SpaChunk {
        offset: u32,
        size: u32,
        stride: i32,
        flags: i32,
    }

    struct Pw {
        _lib: libloading::Library,
        init: unsafe extern "C" fn(*mut c_int, *mut *mut *mut c_char),
        thread_loop_new: unsafe extern "C" fn(*const c_char, *const c_void) -> *mut c_void,
        thread_loop_get_loop: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
        thread_loop_start: unsafe extern "C" fn(*mut c_void) -> c_int,
        thread_loop_stop: unsafe extern "C" fn(*mut c_void),
        thread_loop_destroy: unsafe extern "C" fn(*mut c_void),
        thread_loop_lock: unsafe extern "C" fn(*mut c_void),
        thread_loop_unlock: unsafe extern "C" fn(*mut c_void),
        context_new: unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> *mut c_void,
        context_destroy: unsafe extern "C" fn(*mut c_void),
        context_connect_fd: unsafe extern "C" fn(*mut c_void, c_int, *mut c_void, usize) -> *mut c_void,
        core_disconnect: unsafe extern "C" fn(*mut c_void) -> c_int,
        properties_new_string: unsafe extern "C" fn(*const c_char) -> *mut c_void,
        stream_new: unsafe extern "C" fn(*mut c_void, *const c_char, *mut c_void) -> *mut c_void,
        stream_add_listener: unsafe extern "C" fn(*mut c_void, *mut SpaHook, *const StreamEvents, *mut c_void),
        stream_connect: unsafe extern "C" fn(*mut c_void, c_int, u32, c_int, *mut *const u8, u32) -> c_int,
        stream_disconnect: unsafe extern "C" fn(*mut c_void) -> c_int,
        stream_destroy: unsafe extern "C" fn(*mut c_void),
        stream_dequeue_buffer: unsafe extern "C" fn(*mut c_void) -> *mut PwBuffer,
        stream_queue_buffer: unsafe extern "C" fn(*mut c_void, *mut PwBuffer) -> c_int,
    }

    fn load() -> Result<Pw, String> {
        unsafe {
            let lib = ["libpipewire-0.3.so.0", "libpipewire-0.3.so"]
                .iter()
                .find_map(|n| libloading::Library::new(n).ok())
                .ok_or("Screen sharing needs PipeWire (libpipewire-0.3), which isn't installed")?;
            macro_rules! f {
                ($n:literal) => {
                    *lib.get(concat!($n, "\0").as_bytes()).map_err(|e| format!("PipeWire: {e}"))?
                };
            }
            Ok(Pw {
                init: f!("pw_init"),
                thread_loop_new: f!("pw_thread_loop_new"),
                thread_loop_get_loop: f!("pw_thread_loop_get_loop"),
                thread_loop_start: f!("pw_thread_loop_start"),
                thread_loop_stop: f!("pw_thread_loop_stop"),
                thread_loop_destroy: f!("pw_thread_loop_destroy"),
                thread_loop_lock: f!("pw_thread_loop_lock"),
                thread_loop_unlock: f!("pw_thread_loop_unlock"),
                context_new: f!("pw_context_new"),
                context_destroy: f!("pw_context_destroy"),
                context_connect_fd: f!("pw_context_connect_fd"),
                core_disconnect: f!("pw_core_disconnect"),
                properties_new_string: f!("pw_properties_new_string"),
                stream_new: f!("pw_stream_new"),
                stream_add_listener: f!("pw_stream_add_listener"),
                stream_connect: f!("pw_stream_connect"),
                stream_disconnect: f!("pw_stream_disconnect"),
                stream_destroy: f!("pw_stream_destroy"),
                stream_dequeue_buffer: f!("pw_stream_dequeue_buffer"),
                stream_queue_buffer: f!("pw_stream_queue_buffer"),
                _lib: lib,
            })
        }
    }

    // SPA ids (spa/utils/type.h, spa/param/format.h, spa/param/video/raw.h)
    const T_ID: u32 = 3;
    const T_RECT: u32 = 10;
    const T_FRACTION: u32 = 11;
    const T_OBJECT: u32 = 15;
    const T_CHOICE: u32 = 19;
    const OBJECT_FORMAT: u32 = 0x40003;
    const PARAM_ENUM_FORMAT: u32 = 3;
    const PARAM_FORMAT: u32 = 4;
    const KEY_MEDIA_TYPE: u32 = 1;
    const KEY_MEDIA_SUBTYPE: u32 = 2;
    const KEY_VIDEO_FORMAT: u32 = 0x20001;
    const KEY_VIDEO_SIZE: u32 = 0x20003;
    const KEY_VIDEO_FRAMERATE: u32 = 0x20004;
    const MEDIA_VIDEO: u32 = 2;
    const SUBTYPE_RAW: u32 = 1;
    const CHOICE_RANGE: u32 = 1;
    const CHOICE_ENUM: u32 = 3;
    const FMT_RGBX: u32 = 7;
    const FMT_BGRX: u32 = 8;
    const FMT_RGBA: u32 = 11;
    const FMT_BGRA: u32 = 12;

    fn push(b: &mut Vec<u8>, v: u32) {
        b.extend_from_slice(&v.to_ne_bytes());
    }
    fn pad(b: &mut Vec<u8>) {
        while b.len() % 8 != 0 {
            b.push(0);
        }
    }
    fn prop_id(b: &mut Vec<u8>, key: u32, v: u32) {
        push(b, key);
        push(b, 0);
        push(b, 4);
        push(b, T_ID);
        push(b, v);
        pad(b);
    }
    /// A choice property: `values` are the child values, each `child_size` bytes.
    fn prop_choice(b: &mut Vec<u8>, key: u32, choice: u32, child_type: u32, child_size: u32, values: &[u32]) {
        push(b, key);
        push(b, 0);
        let n = values.len() as u32 * 4 / child_size;
        push(b, 16 + n * child_size);
        push(b, T_CHOICE);
        push(b, choice);
        push(b, 0);
        push(b, child_size);
        push(b, child_type);
        for v in values {
            push(b, *v);
        }
        pad(b);
    }

    /// The formats we take: 32-bit RGB in either order, any size, up to 60 frames a second.
    fn enum_format() -> Vec<u8> {
        let mut props = vec![];
        prop_id(&mut props, KEY_MEDIA_TYPE, MEDIA_VIDEO);
        prop_id(&mut props, KEY_MEDIA_SUBTYPE, SUBTYPE_RAW);
        prop_choice(&mut props, KEY_VIDEO_FORMAT, CHOICE_ENUM, T_ID, 4, &[FMT_BGRX, FMT_BGRX, FMT_BGRA, FMT_RGBX, FMT_RGBA]);
        prop_choice(&mut props, KEY_VIDEO_SIZE, CHOICE_RANGE, T_RECT, 8, &[1920, 1080, 1, 1, 8192, 8192]);
        prop_choice(&mut props, KEY_VIDEO_FRAMERATE, CHOICE_RANGE, T_FRACTION, 8, &[15, 1, 0, 1, 60, 1]);
        let mut b = vec![];
        push(&mut b, 8 + props.len() as u32);
        push(&mut b, T_OBJECT);
        push(&mut b, OBJECT_FORMAT);
        push(&mut b, PARAM_ENUM_FORMAT);
        b.extend_from_slice(&props);
        b
    }

    /// The format PipeWire settled on: (video format, width, height).
    unsafe fn read_format(pod: *const u8) -> Option<(u32, u32, u32)> {
        let rd = |o: usize| unsafe { u32::from_ne_bytes(std::ptr::read_unaligned(pod.add(o) as *const [u8; 4])) };
        let size = rd(0) as usize;
        if rd(4) != T_OBJECT {
            return None;
        }
        let (mut fmt, mut w, mut h) = (0, 0, 0);
        let mut o = 16; // header + object type + id
        while o + 16 <= 8 + size {
            let key = rd(o);
            let vsize = rd(o + 8) as usize;
            let vtype = rd(o + 12);
            let body = o + 16;
            // a fixed value, or the first (default) value of a choice
            let (t, at) = if vtype == T_CHOICE { (rd(body + 12), body + 16) } else { (vtype, body) };
            match (key, t) {
                (KEY_VIDEO_FORMAT, T_ID) => fmt = rd(at),
                (KEY_VIDEO_SIZE, T_RECT) => {
                    w = rd(at);
                    h = rd(at + 4);
                }
                _ => {}
            }
            o = body + vsize.div_ceil(8) * 8;
        }
        Some((fmt, w, h))
    }

    struct State {
        pw: Arc<Pw>,
        stream: *mut c_void,
        on_frame: OnFrame,
        format: (u32, u32, u32),
        stop: Arc<AtomicBool>,
        last: std::time::Instant,
    }

    unsafe extern "C" fn on_param(data: *mut c_void, id: u32, pod: *const u8) {
        if id != PARAM_FORMAT || pod.is_null() {
            return;
        }
        let st = unsafe { &mut *(data as *mut State) };
        if let Some(f) = unsafe { read_format(pod) } {
            st.format = f;
        }
    }

    unsafe extern "C" fn on_state(data: *mut c_void, _old: c_int, state: c_int, _err: *const c_char) {
        let st = unsafe { &mut *(data as *mut State) };
        // -1: error, 0: unconnected (the portal session ended: someone pressed "Stop sharing")
        if state <= 0 {
            st.stop.store(true, Ordering::Relaxed);
        }
    }

    unsafe extern "C" fn on_process(data: *mut c_void) {
        let st = unsafe { &mut *(data as *mut State) };
        let b = unsafe { (st.pw.stream_dequeue_buffer)(st.stream) };
        if b.is_null() {
            return;
        }
        // about 15 frames a second is plenty for a shared screen
        if st.last.elapsed() >= std::time::Duration::from_millis(60) {
            unsafe {
                let buf = &*(*b).buffer;
                if buf.n_datas > 0 && !buf.datas.is_null() {
                    let d = &*buf.datas;
                    let (fmt, w, h) = st.format;
                    if !d.data.is_null() && !d.chunk.is_null() && w > 0 && h > 0 {
                        let c = &*d.chunk;
                        let stride = if c.stride > 0 { c.stride as usize } else { w as usize * 4 };
                        let len = (stride * h as usize).min(d.maxsize as usize);
                        if c.size > 0 && len >= stride * h as usize {
                            let off = (c.offset % d.maxsize.max(1)) as usize;
                            let bytes = std::slice::from_raw_parts((d.data as *const u8).add(off), len.min(d.maxsize as usize - off));
                            if bytes.len() >= stride * (h as usize - 1) + w as usize * 4 {
                                st.last = std::time::Instant::now();
                                (st.on_frame)(bytes, w as usize, h as usize, stride, fmt == FMT_RGBX || fmt == FMT_RGBA);
                            }
                        }
                    }
                }
            }
        }
        unsafe { (st.pw.stream_queue_buffer)(st.stream, b) };
    }

    pub struct Running {
        pw: Arc<Pw>,
        thread_loop: *mut c_void,
        context: *mut c_void,
        core: *mut c_void,
        stream: *mut c_void,
        _hook: Box<SpaHook>,
        _events: Box<StreamEvents>,
        state: *mut State,
    }
    unsafe impl Send for Running {}
    unsafe impl Sync for Running {}

    impl Drop for Running {
        fn drop(&mut self) {
            unsafe {
                (self.pw.thread_loop_lock)(self.thread_loop);
                (self.pw.stream_disconnect)(self.stream);
                (self.pw.stream_destroy)(self.stream);
                (self.pw.core_disconnect)(self.core);
                (self.pw.thread_loop_unlock)(self.thread_loop);
                (self.pw.thread_loop_stop)(self.thread_loop);
                (self.pw.context_destroy)(self.context);
                (self.pw.thread_loop_destroy)(self.thread_loop);
                drop(Box::from_raw(self.state));
            }
        }
    }

    pub fn run(fd: c_int, node: u32, on_frame: OnFrame, stop: Arc<AtomicBool>) -> Result<Running, String> {
        let pw = Arc::new(load()?);
        unsafe {
            (pw.init)(std::ptr::null_mut(), std::ptr::null_mut());
            let name = CString::new("jace-screen").unwrap();
            let thread_loop = (pw.thread_loop_new)(name.as_ptr(), std::ptr::null());
            if thread_loop.is_null() {
                return Err("PipeWire wouldn't start".into());
            }
            let context = (pw.context_new)((pw.thread_loop_get_loop)(thread_loop), std::ptr::null_mut(), 0);
            if context.is_null() {
                (pw.thread_loop_destroy)(thread_loop);
                return Err("PipeWire wouldn't start".into());
            }
            if (pw.thread_loop_start)(thread_loop) < 0 {
                (pw.context_destroy)(context);
                (pw.thread_loop_destroy)(thread_loop);
                return Err("PipeWire wouldn't start".into());
            }
            (pw.thread_loop_lock)(thread_loop);
            let core = (pw.context_connect_fd)(context, fd, std::ptr::null_mut(), 0);
            if core.is_null() {
                (pw.thread_loop_unlock)(thread_loop);
                (pw.thread_loop_stop)(thread_loop);
                (pw.context_destroy)(context);
                (pw.thread_loop_destroy)(thread_loop);
                return Err("Couldn't connect to the screen share".into());
            }
            let props = CString::new("{ media.type = Video media.category = Capture media.role = Screen }").unwrap();
            let stream = (pw.stream_new)(core, name.as_ptr(), (pw.properties_new_string)(props.as_ptr()));
            let state = Box::into_raw(Box::new(State { pw: pw.clone(), stream, on_frame, format: (FMT_BGRX, 0, 0), stop, last: std::time::Instant::now() - std::time::Duration::from_secs(1) }));
            let events = Box::new(StreamEvents {
                version: 2,
                destroy: std::ptr::null(),
                state_changed: Some(on_state),
                control_info: std::ptr::null(),
                io_changed: std::ptr::null(),
                param_changed: Some(on_param),
                add_buffer: std::ptr::null(),
                remove_buffer: std::ptr::null(),
                process: Some(on_process),
                drained: std::ptr::null(),
                command: std::ptr::null(),
                trigger_done: std::ptr::null(),
            });
            let mut hook: Box<SpaHook> = Box::new(std::mem::zeroed());
            (pw.stream_add_listener)(stream, &mut *hook, &*events, state as *mut c_void);
            let param = enum_format();
            let mut params = [param.as_ptr()];
            // 0 = PW_DIRECTION_INPUT; AUTOCONNECT | MAP_BUFFERS
            let r = (pw.stream_connect)(stream, 0, node, 1 | 4, params.as_mut_ptr(), 1);
            (pw.thread_loop_unlock)(thread_loop);
            let running = Running { pw, thread_loop, context, core, stream, _hook: hook, _events: events, state };
            if r < 0 {
                return Err("Couldn't open the screen share".into());
            }
            Ok(running)
        }
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn format_pod_reads_back() {
            let p = super::enum_format();
            let (fmt, w, h) = unsafe { super::read_format(p.as_ptr()) }.unwrap();
            assert_eq!((fmt, w, h), (super::FMT_BGRX, 1920, 1080));
            assert_eq!(p.len() % 8, 0);
        }
    }
}
