#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-login-backend — display-manager/session inventory CLI.
//!
//! Usage: sigmaos-login-backend sessions|dm|autologin [dm-name]

use login_manager_backend as lib;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: sigmaos-login-backend <sessions|dm|autologin>");
        return ExitCode::from(2);
    }
    match args[1].as_str() {
        "sessions" => {
            let (wl, x11) = lib::inventory();
            println!("wayland sessions: {}", wl.len());
            for s in &wl {
                println!("  {:<24} {}", s.name, s.exec);
            }
            println!("x11 sessions: {}", x11.len());
            for s in &x11 {
                println!("  {:<24} {}", s.name, s.exec);
            }
            ExitCode::SUCCESS
        }
        "dm" => match lib::detect_dm() {
            Some(dm) => {
                println!("display manager: {dm}");
                ExitCode::SUCCESS
            }
            None => {
                println!("no active display manager detected");
                ExitCode::FAILURE
            }
        },
        "autologin" => {
            let dm = args.get(2).map(String::as_str).or_else(|| lib::detect_dm());
            match dm {
                Some(d) if lib::autologin_enabled(d) => {
                    println!("{d}: autologin ENABLED");
                    ExitCode::FAILURE // security posture: warn
                }
                Some(d) => {
                    println!("{d}: autologin disabled/unknown");
                    ExitCode::SUCCESS
                }
                None => {
                    println!("no DM detected");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("usage: sigmaos-login-backend <sessions|dm|autologin>");
            ExitCode::from(2)
        }
    }
}
