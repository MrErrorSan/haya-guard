//! Finds, ends and starts programs.
use super::wide;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows_sys::Win32::System::RemoteDesktop::*;
use windows_sys::Win32::System::Threading::*;

pub struct Process {
    pub pid: u32,
    /// Without `.exe`.
    pub name: String,
    pub session: u32,
}

pub fn list() -> Vec<Process> {
    let mut out = vec![];
    // SAFETY: a zeroed entry with its size set; the snapshot handle is closed once.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut e);
        while more != 0 {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            let file = String::from_utf16_lossy(&e.szExeFile[..n]);
            let name = if file.to_lowercase().ends_with(".exe") {
                file[..file.len() - 4].to_string()
            } else {
                file
            };
            let mut session = 0;
            ProcessIdToSessionId(e.th32ProcessID, &mut session);
            out.push(Process {
                pid: e.th32ProcessID,
                name,
                session,
            });
            more = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
    }
    out
}

pub fn path_of(pid: u32) -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: the buffer is passed with its length; the handle is closed once.
    let ok = unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        ok != 0
    };
    ok.then(|| String::from_utf16_lossy(&buf[..len as usize]).into())
}

pub fn name_of(pid: u32) -> Option<String> {
    path_of(pid)?.file_stem().map(|s| s.to_string_lossy().to_lowercase())
}

/// Each copy of exactly this program that runs. One elsewhere with the same name doesn't count.
pub fn running(exe: &Path) -> Vec<Process> {
    let name = exe.file_stem().unwrap_or_default().to_string_lossy();
    let same = |p: &PathBuf| p.to_string_lossy().eq_ignore_ascii_case(&exe.to_string_lossy());
    list()
        .into_iter()
        .filter(|p| p.name.eq_ignore_ascii_case(&name) && path_of(p.pid).as_ref().is_some_and(same))
        .collect()
}

pub fn end(pid: u32) -> bool {
    // SAFETY: the handle is closed once.
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if h.is_null() {
            return false;
        }
        let ok = TerminateProcess(h, 1) != 0;
        CloseHandle(h);
        ok
    }
}

/// Sessions where someone is signed in and using the desktop.
pub fn active_sessions() -> Vec<u32> {
    let mut out = vec![];
    // SAFETY: Windows allocates the list and reports its length; it is freed once.
    unsafe {
        let (mut list, mut n) = (std::ptr::null_mut::<WTS_SESSION_INFOW>(), 0);
        if WTSEnumerateSessionsW(WTS_CURRENT_SERVER_HANDLE, 0, 1, &mut list, &mut n) != 0 {
            for s in std::slice::from_raw_parts(list, n as usize) {
                if s.State == WTSActive && s.SessionId != 0 {
                    out.push(s.SessionId);
                }
            }
            WTSFreeMemory(list.cast());
        }
    }
    out
}

/// Starts `exe` as the person signed in to `session`, with their normal rights. Needs SYSTEM.
pub fn start_in(session: u32, exe: &Path) -> bool {
    let mut command = wide(&format!("\"{}\"", exe.display()));
    let mut desktop = wide(r"winsta0\default");
    // SAFETY: all strings outlive the call, structs are zeroed with their size set, and every handle is closed once.
    unsafe {
        let mut token = std::ptr::null_mut();
        if WTSQueryUserToken(session, &mut token) == 0 {
            return false;
        }
        let mut env = std::ptr::null_mut();
        CreateEnvironmentBlock(&mut env, token, 0);
        let mut si: STARTUPINFOW = std::mem::zeroed();
        si.cb = size_of::<STARTUPINFOW>() as u32;
        si.lpDesktop = desktop.as_mut_ptr();
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        let ok = CreateProcessAsUserW(
            token,
            std::ptr::null(),
            command.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            CREATE_UNICODE_ENVIRONMENT,
            env,
            std::ptr::null(),
            &si,
            &mut pi,
        ) != 0;
        if ok {
            CloseHandle(pi.hThread);
            CloseHandle(pi.hProcess);
        }
        if !env.is_null() {
            DestroyEnvironmentBlock(env);
        }
        CloseHandle(token);
        ok
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_this_process() {
        let me = std::process::id();
        let p = super::list().into_iter().find(|p| p.pid == me).unwrap();
        assert_eq!(super::name_of(me).unwrap(), p.name.to_lowercase());
        let exe = std::env::current_exe().unwrap();
        assert!(super::running(&exe).iter().any(|r| r.pid == me));
        assert!(super::running(&std::path::Path::new("C:\\elsewhere").join(exe.file_name().unwrap())).is_empty());
    }
}
