//! The test process's own job, so the ConPTY hosts and programs a test starts end with the test process.

use windows_sys::Win32::{
    Foundation::ERROR_MORE_DATA,
    System::{
        JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOBOBJECT_BASIC_PROCESS_ID_LIST, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JobObjectBasicProcessIdList, JobObjectExtendedLimitInformation,
            QueryInformationJobObject, SetInformationJobObject,
        },
        Threading::GetCurrentProcess,
    },
};

/// Puts the test process in a job of its own that ends every process in it when the test process exits.
pub fn own() -> Result<(), String> {
    // SAFETY: a job with no attributes and no name.
    let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if job.is_null() {
        return Err(format!(
            "pty: no job for the test process: {}",
            std::io::Error::last_os_error()
        ));
    }
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: the job is open; the limits are the class's structure and their size is passed.
    let limited = unsafe {
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        )
    };
    if limited == 0 {
        return Err(format!(
            "pty: the test process's job would not end its processes on close: {}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: the job is open and the current process's pseudo handle is always valid.
    if unsafe { AssignProcessToJobObject(job, GetCurrentProcess()) } == 0 {
        return Err(format!(
            "pty: the test process not put in its job: {}",
            std::io::Error::last_os_error()
        ));
    }
    log::info!(
        "pty: the test process {} runs in a job of its own",
        std::process::id()
    );
    // The handle stays open for the process's life; the system closes it at exit, which ends the job.
    Ok(())
}

/// The limits of the innermost job this process runs in.
fn limits() -> Result<u32, String> {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    // SAFETY: a null job names the caller's own; the limits are the class's structure and their size is passed.
    let read = unsafe {
        QueryInformationJobObject(
            std::ptr::null_mut(),
            JobObjectExtendedLimitInformation,
            (&raw mut limits).cast(),
            size_of_val(&limits) as u32,
            std::ptr::null_mut(),
        )
    };
    if read == 0 {
        return Err(format!(
            "the test process's job unread: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(limits.BasicLimitInformation.LimitFlags)
}

/// The ids of every process in the innermost job this process runs in.
fn members() -> Result<Vec<u32>, String> {
    let head = size_of::<JOBOBJECT_BASIC_PROCESS_ID_LIST>() / size_of::<usize>() - 1;
    let mut room = 64;
    loop {
        let mut buffer = vec![0usize; head + room];
        // SAFETY: a null job names the caller's own; the buffer is aligned for the list, holds its counts and its size is passed.
        let queried = unsafe {
            QueryInformationJobObject(
                std::ptr::null_mut(),
                JobObjectBasicProcessIdList,
                buffer.as_mut_ptr().cast(),
                size_of_val(buffer.as_slice()) as u32,
                std::ptr::null_mut(),
            )
        };
        let error = std::io::Error::last_os_error();
        // SAFETY: the buffer is at least the list's size and its counts lead it.
        let list = unsafe { &*buffer.as_ptr().cast::<JOBOBJECT_BASIC_PROCESS_ID_LIST>() };
        let assigned = list.NumberOfAssignedProcesses as usize;
        let listed = list.NumberOfProcessIdsInList as usize;
        if queried != 0 && listed >= assigned {
            return Ok(buffer[head..head + listed]
                .iter()
                .map(|&id| id as u32)
                .collect());
        }
        if queried == 0 && error.raw_os_error() != Some(ERROR_MORE_DATA as i32) {
            return Err(format!("the test process's job unlisted: {error}"));
        }
        room = assigned.max(room * 2);
    }
}

#[test]
fn a_test_ends_what_it_starts_when_it_exits() {
    crate::term::beside_test().expect("ConPTY beside the test");
    let flags = limits().expect("the test process runs in a job");
    assert_ne!(flags & JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, 0, "{flags:#x}");
    let me = std::process::id();
    let parent = crate::term::procs::processes()
        .expect("the processes")
        .into_iter()
        .find_map(|(id, parent, _)| (id == me).then_some(parent))
        .expect("the test process is listed");
    let members = members().expect("the job's processes");
    assert!(members.contains(&me), "{members:?}");
    assert!(
        !members.contains(&parent),
        "the job holds {parent}, which started the test"
    );
}
