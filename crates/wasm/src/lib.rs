//! The browser's door into the core: strings in, strings out, one match per module instance.
use brinkline_core::{game::*, pack::*, world::*};
use std::cell::RefCell;

thread_local! { static GAME: RefCell<Option<(Game, Nid)>> = const { RefCell::new(None) }; static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) }; }

/// Room for a string the page is about to write.
#[no_mangle]
pub extern "C" fn alloc(n: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(n.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}
unsafe fn take(p: *mut u8, n: usize) -> String {
    String::from_utf8_lossy(&unsafe { Vec::from_raw_parts(p, n, n.max(1)) }).into_owned()
}
fn put(s: String) -> usize {
    OUT.with(|o| {
        let mut o = o.borrow_mut();
        *o = s.into_bytes();
        o.len()
    })
}
#[no_mangle]
pub extern "C" fn out() -> *const u8 {
    OUT.with(|o| o.borrow().as_ptr())
}

/// Start a match. Empty reply means it worked.
/// # Safety
/// Both pointers come from `alloc` with the lengths given.
#[no_mangle]
pub unsafe extern "C" fn start(pp: *mut u8, pn: usize, sp: *mut u8, sn: usize) -> usize {
    let (p, s) = unsafe { (take(pp, pn), take(sp, sn)) };
    let r = Pack::from_json(&p)
        .and_then(|p| serde_json::from_str::<Setup>(&s).map_err(|e| e.to_string()).and_then(|s| Game::new(p, s)));
    match r {
        Ok(mut g) => {
            let h = g.w.humans().first().copied().unwrap_or(NONE);
            g.w.trace_on = g.w.setup.mode == "sandbox";
            GAME.with(|x| *x.borrow_mut() = Some((g, h)));
            put(String::new())
        }
        Err(e) => put(e),
    }
}
fn with(f: impl FnOnce(&mut Game, Nid) -> String) -> usize {
    let s = GAME.with(|x| x.borrow_mut().as_mut().map(|(g, h)| f(g, *h)));
    put(s.unwrap_or_else(|| "{\"err\":\"No match\"}".into()))
}
/// Run `n` ticks. Returns 1 while the match goes on.
#[no_mangle]
pub extern "C" fn tick(n: u32) -> u32 {
    GAME.with(|x| {
        x.borrow_mut().as_mut().map_or(0, |(g, _)| {
            for _ in 0..n {
                g.tick();
            }
            !g.w.over as u32
        })
    })
}
#[no_mangle]
pub extern "C" fn view(full: u32) -> usize {
    with(|g, h| g.view(h, full != 0))
}
/// # Safety
/// The pointer comes from `alloc` with the length given.
#[no_mangle]
pub unsafe extern "C" fn order(p: *mut u8, n: usize) -> usize {
    let s = unsafe { take(p, n) };
    with(|g, h| g.order_json(h, &s))
}
/// # Safety
/// The pointer comes from `alloc` with the length given.
#[no_mangle]
pub unsafe extern "C" fn query(p: *mut u8, n: usize) -> usize {
    let s = unsafe { take(p, n) };
    with(|g, h| g.query(h, &s))
}
#[no_mangle]
pub extern "C" fn replay() -> usize {
    with(|g, _| serde_json::to_string(&g.replay()).unwrap_or_default())
}
/// Play a recorded match to the end and report both digests.
/// # Safety
/// Both pointers come from `alloc` with the lengths given.
#[no_mangle]
pub unsafe extern "C" fn verify(pp: *mut u8, pn: usize, rp: *mut u8, rn: usize) -> usize {
    let (p, r) = unsafe { (take(pp, pn), take(rp, rn)) };
    let res = Pack::from_json(&p).and_then(|p| {
        serde_json::from_str::<Replay>(&r)
            .map_err(|e| e.to_string())
            .and_then(|r| Game::play(p, &r).map(|g| (r.digest, g.replay().digest)))
    });
    put(match res {
        Ok((a, b)) => serde_json::json!({"recorded": a, "replayed": b, "same": a == b}),
        Err(e) => serde_json::json!({"err": e}),
    }
    .to_string())
}
