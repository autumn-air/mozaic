use std::os::raw::c_int;

use libproc::libproc::bsd_info::BSDInfo;
use libproc::libproc::file_info::{ListFDs, ProcFDType, pidfdinfo};
use libproc::libproc::net_info::{SocketFDInfo, SocketInfoKind, TcpSIState};
use libproc::libproc::proc_pid::{listpidinfo, name, pidinfo};
use libproc::processes::{ProcFilter, pids_by_type};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Listening {
    pub pid: u32,
    pub port: u16,
    pub process: String,
}

pub fn under(roots: &[u32]) -> Vec<Listening> {
    let mut listening: Vec<Listening> = roots
        .iter()
        .flat_map(|&root| std::iter::once(root).chain(descendants(root)))
        .flat_map(listening_in)
        .collect();
    listening.sort();
    listening.dedup_by(|one, other| (one.pid, one.port) == (other.pid, other.port));
    listening
}

pub fn belongs(roots: &[u32], pid: u32) -> bool {
    roots
        .iter()
        .any(|&root| root == pid || descendants(root).contains(&pid))
}

fn descendants(root: u32) -> Vec<u32> {
    let mut found = Vec::new();
    let mut next = vec![root];
    while let Some(parent) = next.pop() {
        for child in pids_by_type(ProcFilter::ByParentProcess { ppid: parent }).unwrap_or_default()
        {
            if child != 0 && !found.contains(&child) {
                found.push(child);
                next.push(child);
            }
        }
    }
    found
}

fn listening_in(pid: u32) -> Vec<Listening> {
    let Ok(id) = i32::try_from(pid) else {
        return Vec::new();
    };
    let Ok(info) = pidinfo::<BSDInfo>(id, 0) else {
        return Vec::new();
    };
    let Ok(fds) = listpidinfo::<ListFDs>(id, info.pbi_nfiles as usize) else {
        return Vec::new();
    };
    let process = name(id).unwrap_or_default();
    fds.iter()
        .filter(|fd| matches!(ProcFDType::from(fd.proc_fdtype), ProcFDType::Socket))
        .filter_map(|fd| {
            let socket = pidfdinfo::<SocketFDInfo>(id, fd.proc_fd).ok()?;
            if !matches!(
                SocketInfoKind::from(socket.psi.soi_kind),
                SocketInfoKind::Tcp
            ) {
                return None;
            }
            let tcp = unsafe { socket.psi.soi_proto.pri_tcp };
            if tcp.tcpsi_state != TcpSIState::Listen as c_int {
                return None;
            }
            let port = u16::try_from(tcp.tcpsi_ini.insi_lport & 0xffff).ok()?;
            Some(Listening {
                pid,
                port: u16::from_be(port),
                process: process.clone(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_listening_on_a_port_is_found_once() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let found: Vec<u16> = under(&[std::process::id()])
            .into_iter()
            .map(|listening| listening.port)
            .filter(|found| *found == port)
            .collect();
        assert_eq!(found, [port]);
    }
}
