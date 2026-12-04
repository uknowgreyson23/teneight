// Today's date for the paperwork (license dates, citations, the CAD).
//
// The game's own date when it keeps a real year, otherwise the PC's. GTA VI's story clock starts
// on 1 January 1970 and never sets a year, which put 1970 on every card, ticket and CAD record.

use zrox::{Date, Game};

/// Windows' SYSTEMTIME.
#[repr(C)]
#[derive(Default)]
struct SystemTime {
    year: u16,
    month: u16,
    weekday: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    ms: u16,
}

/// The date to write on things.
pub fn today(g: &Game<'_>) -> Date {
    let d = g.date();
    if d.year >= 2000 {
        return d;
    }
    pc_date().unwrap_or(Date { year: 2026, ..d })
}

fn pc_date() -> Option<Date> {
    type GetLocalTime = unsafe extern "system" fn(*mut SystemTime);
    // SAFETY: kernel32's documented export; it only fills the struct it is given.
    unsafe {
        let p = zrox::host::resolve_proc("kernel32.dll", "GetLocalTime")?;
        let f: GetLocalTime = core::mem::transmute(p);
        let mut t = SystemTime::default();
        f(&mut t);
        (t.year >= 2000 && (1..=12).contains(&t.month) && (1..=31).contains(&t.day))
            .then(|| Date { day: u32::from(t.day), month: u32::from(t.month), year: u32::from(t.year) })
    }
}
