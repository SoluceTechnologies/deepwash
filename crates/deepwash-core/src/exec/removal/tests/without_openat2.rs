use std::thread;

use libc::{
    BPF_ABS, BPF_JEQ, BPF_JMP, BPF_K, BPF_LD, BPF_RET, BPF_W, PR_SET_NO_NEW_PRIVS, PR_SET_SECCOMP,
    SECCOMP_MODE_FILTER, SECCOMP_RET_ALLOW, SECCOMP_RET_ERRNO, SYS_openat2, prctl, sock_filter,
    sock_fprog,
};

use super::fixtures::{Project, exists};
use crate::exec::removal::{RemovalError, remove_path};
use crate::safety::Refusal;

const NUMBER_OF_THE_CALL: u32 = 0;

fn refuse_openat2_to_this_thread(error: i32) {
    let step = |code: u32, value: u32, when_different: u8| sock_filter {
        code: code as u16,
        jt: 0,
        jf: when_different,
        k: value,
    };
    let mut filter = [
        step(BPF_LD | BPF_W | BPF_ABS, NUMBER_OF_THE_CALL, 0),
        step(BPF_JMP | BPF_JEQ | BPF_K, SYS_openat2 as u32, 1),
        step(
            BPF_RET | BPF_K,
            SECCOMP_RET_ERRNO | error.cast_unsigned(),
            0,
        ),
        step(BPF_RET | BPF_K, SECCOMP_RET_ALLOW, 0),
    ];
    let program = sock_fprog {
        len: filter.len() as u16,
        filter: filter.as_mut_ptr(),
    };
    unsafe {
        assert_eq!(prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0), 0);
        assert_eq!(
            prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &raw const program),
            0
        );
    }
}

#[test]
fn nothing_is_removed_when_the_system_cannot_keep_out_of_a_new_mount() {
    for error in [libc::ENOSYS, libc::EPERM] {
        let project = Project::new();
        let cleared = project.clear_target();
        let outcome = thread::spawn(move || {
            refuse_openat2_to_this_thread(error);
            remove_path(cleared)
        })
        .join()
        .unwrap();
        assert!(
            matches!(
                outcome,
                Err(RemovalError::Refused(Refusal::NoMountProtection { .. }))
            ),
            "{outcome:?}"
        );
        assert!(exists(&project.target.join("debug/deps/app.o")));
        assert!(exists(&project.target.join("empty")));
    }
}
