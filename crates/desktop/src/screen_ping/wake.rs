use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_FAILED};
use windows::Win32::System::Threading::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateEventW, CreateWaitableTimerExW, INFINITE, SetEvent, SetWaitableTimer, TIMER_ALL_ACCESS,
};
use windows::Win32::UI::WindowsAndMessaging::{MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, QS_ALLINPUT};
use windows::core::PCWSTR;

pub(super) struct Wake {
    event: HANDLE,
    timer: HANDLE,
}

unsafe impl Send for Wake {}
unsafe impl Sync for Wake {}

impl Wake {
    pub(super) fn new() -> Self {
        unsafe {
            let timer = |flags: u32| CreateWaitableTimerExW(None, PCWSTR::null(), flags, TIMER_ALL_ACCESS.0);
            let timer = timer(CREATE_WAITABLE_TIMER_HIGH_RESOLUTION).or_else(|_| timer(0)).unwrap_or_default();
            Self { event: CreateEventW(None, false, false, PCWSTR::null()).unwrap_or_default(), timer }
        }
    }

    pub(super) fn signal(&self) {
        let _ = unsafe { SetEvent(self.event) };
    }

    pub(super) fn wait(&self, pause: Option<Duration>) {
        let handles = [self.event, self.timer];
        let used = if pause.is_some() { 2 } else { 1 };
        unsafe {
            if let Some(pause) = pause {
                let due = -((pause.as_nanos() / 100).max(1) as i64);
                let _ = SetWaitableTimer(self.timer, &due, 0, None, None, false);
            }
            if MsgWaitForMultipleObjectsEx(Some(&handles[..used]), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE) == WAIT_FAILED {
                std::thread::sleep(pause.unwrap_or(Duration::MAX).min(Duration::from_millis(14)));
            }
        }
    }
}

impl Drop for Wake {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.event);
            let _ = CloseHandle(self.timer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Instant;

    #[test]
    fn a_wait_ends_on_time_or_as_soon_as_it_is_signaled() {
        let wake = Arc::new(Wake::new());
        let started = Instant::now();
        wake.wait(Some(Duration::from_millis(40)));
        assert!(started.elapsed() >= Duration::from_millis(39));

        wake.signal();
        let started = Instant::now();
        wake.wait(None);
        assert!(started.elapsed() < Duration::from_millis(500));

        let other = wake.clone();
        let started = Instant::now();
        let sender = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            other.signal();
        });
        wake.wait(Some(Duration::from_secs(20)));
        assert!(started.elapsed() < Duration::from_secs(5));
        sender.join().unwrap();
    }
}
