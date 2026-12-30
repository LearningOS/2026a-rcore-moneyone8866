//! Process management syscalls
use crate::task::{change_program_brk, exit_current_and_run_next, suspend_current_and_run_next};

#[repr(C)]
#[derive(Debug)]
pub struct TimeVal {
    pub sec: usize,
    pub usec: usize,
}

/// task exits and submit an exit code
pub fn sys_exit(_exit_code: i32) -> ! {
    trace!("kernel: sys_exit");
    exit_current_and_run_next();
    panic!("Unreachable in sys_exit!");
}

/// current task gives up resources for other tasks
pub fn sys_yield() -> isize {
    trace!("kernel: sys_yield");
    suspend_current_and_run_next();
    0
}

/// YOUR JOB: get time with second and microsecond
/// HINT: You might reimplement it with virtual memory management.
/// HINT: What if [`TimeVal`] is splitted by two pages ?
pub fn sys_get_time(ts: *mut TimeVal, _tz: usize) -> isize {
    let us = crate::timer::get_time_us();
    let words = [us / 1_000_000, us % 1_000_000];
    with_memory(|m| {
        let mut dst = [core::ptr::null_mut(); 16];
        for (i, p) in dst.iter_mut().enumerate() {
            let Some(addr) = (ts as usize)
                .checked_add(i)
                .and_then(|a| m.user_byte(a, true))
            else {
                return -1;
            };
            *p = addr;
        }
        for (p, b) in dst
            .into_iter()
            .zip(words.into_iter().flat_map(usize::to_ne_bytes))
        {
            unsafe { p.write(b) }
        }
        0
    })
}

/// TODO: Finish sys_trace to pass testcases
/// HINT: You might reimplement it with virtual memory management.
pub fn sys_trace(request: usize, id: usize, data: usize) -> isize {
    crate::task::with_task(|t| match request {
        0 | 1 => match t.memory_set.user_byte(id, request == 1) {
            Some(ptr) => unsafe {
                if request == 0 {
                    ptr.read() as isize
                } else {
                    ptr.write(data as u8);
                    0
                }
            },
            None => -1,
        },
        2 => t.calls.get(id).copied().unwrap_or(0) as isize,
        _ => -1,
    })
}

// YOUR JOB: Implement mmap.
pub fn sys_mmap(start: usize, len: usize, prot: usize) -> isize {
    with_memory(|m| m.user_map(start, len, Some(prot)))
}

// YOUR JOB: Implement munmap.
pub fn sys_munmap(start: usize, len: usize) -> isize {
    with_memory(|m| m.user_map(start, len, None))
}
/// change data segment size
pub fn sys_sbrk(size: i32) -> isize {
    trace!("kernel: sys_sbrk");
    if let Some(old_brk) = change_program_brk(size) {
        old_brk as isize
    } else {
        -1
    }
}

fn with_memory(f: impl FnOnce(&mut crate::mm::MemorySet) -> isize) -> isize {
    crate::task::with_task(|task| f(&mut task.memory_set))
}
