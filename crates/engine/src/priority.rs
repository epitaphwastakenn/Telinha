use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::Threading::*;
use windows::core::Interface;

const gpuThreadPriority: i32 = 7;

pub fn raise_thread() {
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
}

pub fn restore_thread() {
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_NORMAL) };
}

pub fn raise_gpu(device: &ID3D11Device) {
    if let Ok(device) = device.cast::<IDXGIDevice>() {
        let _ = unsafe { device.SetGPUThreadPriority(gpuThreadPriority) };
    }
}

pub struct FullSpeed(());

impl FullSpeed {
    pub fn keep() -> Self {
        throttle(PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION);
        Self(())
    }
}

impl Drop for FullSpeed {
    fn drop(&mut self) {
        throttle(0);
    }
}

fn throttle(control: u32) {
    let state = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: control, StateMask: 0 };
    let process: HANDLE = unsafe { GetCurrentProcess() };
    let _ = unsafe { SetProcessInformation(process, ProcessPowerThrottling, &state as *const _ as *const _, size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32) };
}
