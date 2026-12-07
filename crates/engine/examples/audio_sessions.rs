//! Lists audio sessions and flags processes whose ancestor also has a session: with
//! INCLUDE_TARGET_PROCESS_TREE capture, such a child would be heard twice.
use wasapi::{DeviceEnumerator, Direction};

fn main() {
    let _ = wasapi::initialize_mta();
    let mut system = sysinfo::System::new();
    system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let sessions = DeviceEnumerator::new().unwrap().get_default_device(&Direction::Render).unwrap()
        .get_iaudiosessionmanager().unwrap().get_audiosessionenumerator().unwrap();
    let mut pids = Vec::new();
    for i in 0..sessions.get_count().unwrap() {
        if let Ok(pid) = sessions.get_session(i).unwrap().get_process_id() { pids.push(pid) }
    }
    let name = |pid: u32| system.process(sysinfo::Pid::from_u32(pid)).map(|p| p.name().to_string_lossy().into_owned()).unwrap_or("?".into());
    for &pid in &pids {
        let mut chain = Vec::new();
        let mut current = system.process(sysinfo::Pid::from_u32(pid)).and_then(|p| p.parent());
        while let Some(parent) = current {
            chain.push(parent.as_u32());
            current = system.process(parent).and_then(|p| p.parent());
            if chain.len() > 32 { break }
        }
        let covered: Vec<String> = chain.iter().filter(|a| pids.contains(a)).map(|a| format!("{} ({a})", name(*a))).collect();
        println!("{pid:>6} {:<28} {}", name(pid), if covered.is_empty() { String::new() } else { format!("DUPLICADO: já incluso na árvore de {}", covered.join(", ")) });
    }
}
