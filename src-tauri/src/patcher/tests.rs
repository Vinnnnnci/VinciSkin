use std::io::Write;

use super::*;

#[test]
fn a_loader_script_quotes_every_path() {
    let script = loader_script(
        Path::new(r"C:\Program Files\VinciSkin\vinciskin-inj.exe"),
        Path::new(r"C:\Program Files\VinciSkin\cslol-dll-legacy.dll"),
        Path::new(r"D:\Mod Storage\overlay"),
        Path::new(r"C:\Users\A B\AppData\Roaming\com.vinciskin.app\logs\loader-1.log"),
    );

    assert!(script.contains(
        r#""C:\Program Files\VinciSkin\vinciskin-inj.exe" --dll "C:\Program Files\VinciSkin\cslol-dll-legacy.dll" --overlay "D:\Mod Storage\overlay" > "C:\Users\A B\AppData\Roaming\com.vinciskin.app\logs\loader-1.log" 2>&1"#
    ));
}

#[test]
fn a_percent_in_a_path_is_doubled_for_cmd() {
    let script = loader_script(
        Path::new(r"D:\100%\vinciskin-inj.exe"),
        Path::new(r"D:\100%\cslol-dll-legacy.dll"),
        Path::new(r"D:\100%\overlay"),
        Path::new(r"D:\100%\loader.log"),
    );

    assert!(script.contains(r#""D:\100%%\vinciskin-inj.exe""#));
    assert!(script.contains(r#"--dll "D:\100%%\cslol-dll-legacy.dll""#));
    assert!(script.contains(r#"--overlay "D:\100%%\overlay""#));
}

#[test]
fn an_acknowledged_dll_is_injected() {
    let mut inner = Inner::default();

    apply_loader_line(&mut inner, "[inj] dll acknowledged in 812 ms");

    assert_eq!(inner.status.state.as_deref(), Some("injected"));
    assert!(inner.status.error.is_none());
}

#[test]
fn a_target_process_is_attached_but_not_injected() {
    let mut inner = Inner::default();

    apply_loader_line(&mut inner, r#"[inj] game found pid=4242 tid=99"#);
    assert_eq!(inner.status.state.as_deref(), Some("attached"));

    apply_loader_line(&mut inner, "[dll] info: Init done!");
    assert_eq!(inner.status.state.as_deref(), Some("injected"));
}

#[test]
fn a_host_failure_is_the_status_error() {
    let mut inner = Inner::default();

    apply_loader_line(
        &mut inner,
        "[inj] failed: no game window answered in 30 minutes",
    );

    assert_eq!(inner.status.state.as_deref(), Some("failed"));
    assert_eq!(
        inner.status.error.as_deref(),
        Some("no game window answered in 30 minutes")
    );
}

#[test]
fn a_dll_patch_failure_is_the_status_error() {
    let mut inner = Inner::default();

    apply_loader_line(&mut inner, "[dll] error: Failed to patch CreateFileA!");

    assert_eq!(inner.status.state.as_deref(), Some("failed"));
    assert_eq!(
        inner.status.error.as_deref(),
        Some("Failed to patch CreateFileA!")
    );
}

#[test]
fn a_progress_line_is_not_a_failure() {
    let mut inner = Inner::default();

    apply_loader_line(&mut inner, "[inj] waiting for game");
    apply_loader_line(&mut inner, "[dll] info: Init in process!");
    apply_loader_line(
        &mut inner,
        r#"[LoaderDiag] OpenThread(THREAD_QUERY_LIMITED_INFORMATION) failed; Win32=87"#,
    );

    assert!(inner.status.error.is_none());
}

#[test]
fn the_next_scan_drops_the_last_games_verdict() {
    let mut inner = Inner::default();

    apply_loader_line(&mut inner, r#"[inj] game found pid=4242 tid=99"#);
    apply_loader_line(&mut inner, "[dll] info: Init done!");
    assert!(inner.saw_injected);

    apply_loader_line(&mut inner, "[inj] game exited");
    apply_loader_line(&mut inner, "[inj] waiting for game");

    assert!(!inner.saw_attached);
    assert!(!inner.saw_injected);
    assert_eq!(inner.status.state.as_deref(), Some("scanning"));
}

#[test]
fn refresh_reads_only_lines_it_has_not_seen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("loader.log");
    fs::write(&path, "[inj] ready\n").unwrap();

    let mut inner = Inner {
        log_path: Some(path.clone()),
        ..Inner::default()
    };
    refresh_from_log(&mut inner);
    assert!(inner.status.state.is_none());

    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap();
    writeln!(file, "[inj] failed: Win32=5").unwrap();
    drop(file);

    refresh_from_log(&mut inner);
    assert_eq!(inner.status.error.as_deref(), Some("Win32=5"));
    assert_eq!(inner.status.state.as_deref(), Some("failed"));
}

#[test]
fn a_partial_line_waits_for_its_newline() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("loader.log");
    fs::write(&path, "[inj] failed: Win32").unwrap();

    let mut inner = Inner {
        log_path: Some(path.clone()),
        ..Inner::default()
    };
    refresh_from_log(&mut inner);
    assert!(inner.status.error.is_none());

    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap();
    writeln!(file, "=5").unwrap();
    drop(file);

    refresh_from_log(&mut inner);
    assert_eq!(inner.status.error.as_deref(), Some("Win32=5"));
}

#[cfg(windows)]
#[test]
fn a_loader_script_survives_a_chinese_path() {
    use windows_sys::Win32::Globalization::{GetOEMCP, WideCharToMultiByte};

    const SAMPLE: &str = "测试目录";

    /* A console code page that cannot hold the sample would read the same garbage
    from any encoding, so the test says nothing on such a machine. */
    let wide: Vec<u16> = SAMPLE.encode_utf16().collect();
    let mut bytes = vec![0u8; wide.len() * 2 + 2];
    let mut replaced = 0i32;

    // SAFETY: `bytes` is sized for the worst case, and `replaced` is a local.
    let written = unsafe {
        WideCharToMultiByte(
            GetOEMCP(),
            0,
            wide.as_ptr(),
            wide.len() as i32,
            bytes.as_mut_ptr(),
            bytes.len() as i32,
            std::ptr::null(),
            &mut replaced,
        )
    };
    if written <= 0 || replaced != 0 {
        return;
    }

    let dir = tempfile::tempdir().unwrap();
    let chinese = dir.path().join(SAMPLE);
    fs::create_dir(&chinese).unwrap();

    let out = chinese.join("out.txt");
    let script_path = chinese.join("run.cmd");
    write_script(
        &script_path,
        &format!(
            "@echo off\r\necho ok > \"{}\"\r\nexit /b\r\n",
            out.display()
        ),
    )
    .unwrap();

    let status = std::process::Command::new("cmd")
        .arg("/c")
        .arg("call")
        .arg(&script_path)
        .status()
        .unwrap();

    assert!(status.success());
    assert_eq!(fs::read_to_string(&out).unwrap().trim(), "ok");
}
