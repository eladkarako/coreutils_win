// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore (vars/api) fcntl setrlimit setitimer rubout pollable sysconf pgrp GETFD pfds revents POLLRDBAND POLLERR unblockable
// spell-checker:ignore (vars/signals) ABRT ALRM CHLD SEGV SIGABRT SIGALRM SIGBUS SIGCHLD SIGCONT SIGDANGER SIGEMT SIGFPE SIGHUP SIGILL SIGINFO SIGINT SIGIO SIGIOT SIGKILL KILLTHR SIGMIGRATE SIGMSG SIGPIPE SIGPRE SIGPROF SIGPWR SIGQUIT SIGSEGV SIGSTOP SIGSYS SIGTALRM SIGTERM SIGTRAP SIGTSTP SIGTHR SIGTTIN SIGTTOU SIGURG SIGUSR SIGVIRT SIGVTALRM SIGWINCH SIGXCPU SIGXFSZ STKFLT PWR THR TSTP TTIN TTOU VIRT VTALRM XCPU XFSZ SIGCLD SIGPOLL SIGWAITING SIGAIOCANCEL SIGLWP SIGFREEZE SIGTHAW SIGCANCEL SIGLOST SIGXRES SIGJVM SIGRTMIN SIGRT SIGRTMAX TALRM AIOCANCEL XRES RTMIN RTMAX LTOSTOP SIGSIGTERM SIGSIGKILL

//! This module provides a way to handle signals in a platform-independent way.
//! It provides a way to convert signal names to their corresponding values and vice versa.
//! It also provides a way to ignore the SIGINT signal and enable pipe errors.

/// The default signal value.
pub static DEFAULT_SIGNAL: usize = 15;

// Windows has no POSIX signals, but utilities that emulate signal delivery
// (e.g. `timeout`) accept the POSIX names/numbers so cross-platform scripts
// keep working. The Linux layout is used so that synthesized `128 + n` exit
// codes (130, 137, 143, ...) match what such scripts expect.
pub static ALL_SIGNALS: [&str; 32] = [
    "EXIT", "HUP", "INT", "QUIT", "ILL", "TRAP", "ABRT", "BUS",
    "FPE", "KILL", "USR1", "SEGV", "USR2", "PIPE", "ALRM", "TERM",
    "STKFLT", "CHLD", "CONT", "STOP", "TSTP", "TTIN", "TTOU", "URG",
    "XCPU", "XFSZ", "VTALRM", "PROF", "WINCH", "POLL", "PWR", "SYS",
];

/// Returns the signal number for a given signal name or value.
pub fn signal_by_name_or_value(
    signal_name_or_value: &str
) -> Option<usize> {
    let signal_name_upcase = signal_name_or_value.to_uppercase();
    if let Some(value) = signal_name_upcase
        .parse()
        .ok()
        .filter(|&v| is_signal(v))
    {
        return Some(value);
    }

    let signal_name = signal_name_upcase
        .strip_prefix("SIG")
        .unwrap_or(&signal_name_upcase);

    if let Some(pos) = ALL_SIGNALS
        .iter()
        .position(|&s| s == signal_name)
    {
        return Some(pos);
    }

    if let Some(value) = signal_alias_value(signal_name) {
        return Some(value);
    }

    realtime_signal_bounds().and_then(|(rtmin, rtmax)| {
        if let Some(s) = signal_name.strip_prefix("RTMIN+")
            && let Ok(n) = s.parse::<usize>()
        {
            let value = rtmin + n;
            return (value >= rtmin && value <= rtmax)
                .then_some(value);
        }

        if let Some(s) = signal_name.strip_prefix("RTMAX-")
            && let Ok(n) = s.parse::<usize>()
        {
            let value = rtmax - n;
            return (value >= rtmin && value <= rtmax)
                .then_some(value);
        }

        match signal_name {
            "RTMIN" => Some(rtmin),
            "RTMAX" => Some(rtmax),
            _ => None,
        }
    })
}

fn signal_alias_value(_signal_name: &str) -> Option<usize> {
    None
}

/// Returns true if the given number is a valid signal number.
pub fn is_signal(num: usize) -> bool {
    if num < ALL_SIGNALS.len() {
        return true;
    }

    if let Some((rtmin, rtmax)) = realtime_signal_bounds() {
        return num >= rtmin && num <= rtmax;
    }

    false
}

/// Returns the signal name for a given signal value.
pub fn signal_name_by_value(signal_value: usize) -> Option<String> {
    if let Some(name) = ALL_SIGNALS.get(signal_value).copied() {
        return Some(name.to_string());
    }

    realtime_signal_bounds().and_then(|(rtmin, rtmax)| {
        if signal_value == rtmin {
            Some("RTMIN".to_string())
        } else if signal_value == rtmax {
            Some("RTMAX".to_string())
        } else if signal_value > rtmin && signal_value < rtmax {
            let n = signal_value - rtmin;
            Some(format!("RTMIN+{n}"))
        } else {
            None
        }
    })
}

/// Returns the values of SIGRTMIN and SIGRTMAX if defined on this platform.
pub fn realtime_signal_bounds() -> Option<(usize, usize)> {
    None
}

/// Returns the largest signal number that list-style interfaces should accept.
pub fn signal_number_upper_bound() -> usize {
    let base = ALL_SIGNALS.len() - 1;

    realtime_signal_bounds()
        .map_or(base, |(_, rtmax)| rtmax.max(base))
}

/// Returns the signal name for list-style interfaces.
pub fn signal_list_name_by_value(
    signal_value: usize
) -> Option<String> {
    if let Some(signal_name) = signal_name_by_value(signal_value) {
        return Some(signal_name);
    }

    realtime_signal_bounds().and_then(|(rtmin, rtmax)| {
        if signal_value == rtmin {
            Some("RTMIN".to_string())
        } else if signal_value == rtmax {
            Some("RTMAX".to_string())
        } else {
            None
        }
    })
}

/// Returns the signal value for list-style interfaces.
pub fn signal_list_value_by_name_or_number(
    spec: &str
) -> Option<usize> {
    let spec_upcase = spec.to_uppercase();

    if let Ok(value) = spec_upcase.parse::<usize>() {
        return (value <= signal_number_upper_bound())
            .then_some(value);
    }

    if let Some(value) = signal_by_name_or_value(&spec_upcase) {
        return Some(value);
    }

    let signal_name = spec_upcase
        .strip_prefix("SIG")
        .unwrap_or(&spec_upcase);
    realtime_signal_bounds().and_then(|(rtmin, rtmax)| {
        match signal_name {
            "RTMIN" => Some(rtmin),
            "RTMAX" => Some(rtmax),
            _ => None,
        }
    })
}

#[test]
fn signal_by_value() {
    assert_eq!(signal_by_name_or_value("0"), Some(0));
    for (value, _signal) in ALL_SIGNALS.iter().enumerate() {
        assert_eq!(
            signal_by_name_or_value(&value.to_string()),
            Some(value)
        );
    }
}

#[test]
fn signal_by_short_name() {
    for (value, signal) in ALL_SIGNALS.iter().enumerate() {
        assert_eq!(signal_by_name_or_value(signal), Some(value));
    }
}

#[test]
fn signal_by_long_name() {
    for (value, signal) in ALL_SIGNALS.iter().enumerate() {
        assert_eq!(
            signal_by_name_or_value(&format!("SIG{signal}")),
            Some(value)
        );
    }
}

#[test]
fn signal_by_doubled_sig_prefix_is_rejected() {
    // A doubled "SIG" (e.g. a typo'd "SIGSIGTERM") must not resolve to a real
    // signal: only one leading "SIG" is ever part of the canonical name.
    assert_eq!(signal_by_name_or_value("SIGSIGTERM"), None);
    assert_eq!(
        signal_list_value_by_name_or_number("SIGSIGKILL"),
        None
    );
}

#[test]
fn name() {
    for (value, signal) in ALL_SIGNALS.iter().enumerate() {
        assert_eq!(
            signal_name_by_value(value),
            Some(signal.to_string())
        );
    }
}

#[test]
fn list_signal_names_match_static_signal_names() {
    for (value, signal) in ALL_SIGNALS.iter().enumerate() {
        assert_eq!(
            signal_list_name_by_value(value),
            Some(signal.to_string())
        );
    }
}

#[test]
fn list_signal_numbers_follow_upper_bound() {
    assert_eq!(
        signal_list_value_by_name_or_number(
            &signal_number_upper_bound().to_string()
        ),
        Some(signal_number_upper_bound())
    );
    assert_eq!(
        signal_list_value_by_name_or_number(
            &(signal_number_upper_bound() + 1).to_string()
        ),
        None
    );
}
