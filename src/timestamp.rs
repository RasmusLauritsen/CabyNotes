use gtk::glib;
use std::ffi::CStr;

pub fn format(date_time: &glib::DateTime, twelve_hour: bool) -> Result<String, glib::BoolError> {
    let pattern = if twelve_hour {
        "%l:%M %p %x"
    } else {
        "%H:%M %x"
    };
    Ok(date_time.format(pattern)?.trim_start().to_owned())
}

pub fn now() -> Result<String, glib::BoolError> {
    let sample = glib::DateTime::now_local()?;
    // GTK initializes the process locale. Copy the locale's time format before examining it.
    let pattern = unsafe { CStr::from_ptr(libc::nl_langinfo(libc::T_FMT)) }.to_string_lossy();
    let twelve_hour = ["%I", "%l", "%r", "%p", "%OI"]
        .iter()
        .any(|token| pattern.contains(token));
    format(&sample, twelve_hour)
}
