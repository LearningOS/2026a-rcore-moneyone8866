//! File and filesystem-related syscalls
use crate::fs::{open_file, OpenFlags, Stat};
use crate::mm::{translated_byte_buffer, translated_str, UserBuffer};
use crate::task::{current_task, current_user_token};

pub fn sys_write(fd: usize, buf: *const u8, len: usize) -> isize {
    trace!("kernel:pid[{}] sys_write", current_task().unwrap().pid.0);
    let token = current_user_token();
    let task = current_task().unwrap();
    let inner = task.inner_exclusive_access();
    if fd >= inner.fd_table.len() {
        return -1;
    }
    if let Some(file) = &inner.fd_table[fd] {
        if !file.writable() {
            return -1;
        }
        let file = file.clone();
        // release current task TCB manually to avoid multi-borrow
        drop(inner);
        file.write(UserBuffer::new(translated_byte_buffer(token, buf, len))) as isize
    } else {
        -1
    }
}

pub fn sys_read(fd: usize, buf: *const u8, len: usize) -> isize {
    trace!("kernel:pid[{}] sys_read", current_task().unwrap().pid.0);
    let token = current_user_token();
    let task = current_task().unwrap();
    let inner = task.inner_exclusive_access();
    if fd >= inner.fd_table.len() {
        return -1;
    }
    if let Some(file) = &inner.fd_table[fd] {
        let file = file.clone();
        if !file.readable() {
            return -1;
        }
        // release current task TCB manually to avoid multi-borrow
        drop(inner);
        trace!("kernel: sys_read .. file.read");
        file.read(UserBuffer::new(translated_byte_buffer(token, buf, len))) as isize
    } else {
        -1
    }
}

pub fn sys_open(path: *const u8, flags: u32) -> isize {
    trace!("kernel:pid[{}] sys_open", current_task().unwrap().pid.0);
    let task = current_task().unwrap();
    let token = current_user_token();
    let path = translated_str(token, path);
    if let Some(inode) = open_file(path.as_str(), OpenFlags::from_bits(flags).unwrap()) {
        let mut inner = task.inner_exclusive_access();
        let fd = inner.alloc_fd();
        inner.fd_table[fd] = Some(inode);
        fd as isize
    } else {
        -1
    }
}

pub fn sys_close(fd: usize) -> isize {
    trace!("kernel:pid[{}] sys_close", current_task().unwrap().pid.0);
    let task = current_task().unwrap();
    let mut inner = task.inner_exclusive_access();
    if fd >= inner.fd_table.len() {
        return -1;
    }
    if inner.fd_table[fd].is_none() {
        return -1;
    }
    inner.fd_table[fd].take();
    0
}

/// YOUR JOB: Implement fstat.
pub fn sys_fstat(fd: usize, st: *mut Stat) -> isize {
    let owner = current_task().unwrap();
    let inner = owner.inner_exclusive_access();
    let Some(stat) = inner
        .fd_table
        .get(fd)
        .and_then(Option::as_ref)
        .and_then(|f| f.stat())
    else {
        return -1;
    };
    let mut dest = alloc::vec::Vec::new();
    for i in 0..core::mem::size_of::<Stat>() {
        let Some(ptr) = (st as usize)
            .checked_add(i)
            .and_then(|addr| inner.memory_set.user_byte(addr, true))
        else {
            return -1;
        };
        dest.push(ptr);
    }
    for (i, ptr) in dest.into_iter().enumerate() {
        unsafe {
            ptr.write((&stat as *const Stat as *const u8).add(i).read());
        }
    }
    0
}

/// YOUR JOB: Implement linkat.
pub fn sys_linkat(old: *const u8, new: *const u8) -> isize {
    let token = current_user_token();
    crate::fs::ROOT_INODE
        .link(&translated_str(token, old), &translated_str(token, new))
        .map_or(-1, |_| 0)
}

/// YOUR JOB: Implement unlinkat.
pub fn sys_unlinkat(name: *const u8) -> isize {
    let name = translated_str(current_user_token(), name);
    // Keep the inode alive until the directory update completes.
    let Some(_file) = open_file(&name, OpenFlags::RDONLY) else {
        return -1;
    };
    crate::fs::ROOT_INODE.unlink(&name).map_or(-1, |_| 0)
}
