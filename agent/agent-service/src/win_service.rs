//! Windows Service Control Manager (SCM) integration via `windows-service`.
//!
//! When launched with `--service`, `agent-service` registers with the Windows SCM,
//! reports `Running`, transitions through `StopPending` on `Stop`/`Shutdown`,
//! removes `helper.token` cleanly (`SEC-50`), and reports `Stopped`.

#[cfg(target_os = "windows")]
pub mod imp {
    use anyhow::Result;
    use std::ffi::OsString;
    use std::sync::mpsc;
    use std::time::Duration;
    use windows_service::service::{
        ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus,
        ServiceType,
    };
    use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
    use windows_service::{define_windows_service, service_dispatcher};

    const SERVICE_NAME: &str = "LaptopControlService";

    define_windows_service!(ffi_service_main, service_main);

    pub fn run_as_service() -> Result<()> {
        service_dispatcher::start(SERVICE_NAME, ffi_service_main)
            .map_err(|e| anyhow::anyhow!("failed to start Windows service dispatcher: {e}"))
    }

    fn service_main(_arguments: Vec<OsString>) {
        if let Err(err) = run_service_inner() {
            tracing::error!("Windows service exited with error: {err:#}");
        }
    }

    fn run_service_inner() -> Result<()> {
        crate::win_security::enable_dll_search_hardening();

        let (stop_tx, stop_rx) = mpsc::channel::<()>();

        let status_handle =
            service_control_handler::register(SERVICE_NAME, move |control_event| {
                match control_event {
                    ServiceControl::Stop | ServiceControl::Shutdown => {
                        let _ = stop_tx.send(());
                        ServiceControlHandlerResult::NoError
                    }
                    ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
                    _ => ServiceControlHandlerResult::NotImplemented,
                }
            })?;

        status_handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: ServiceState::Running,
            controls_accepted: ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN,
            exit_code: ServiceExitCode::Win32(0),
            checkpoint: 0,
            wait_hint: Duration::default(),
            process_id: None,
        })?;

        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()?;

        runtime.block_on(async move {
            tokio::select! {
                res = crate::run_server(true) => {
                    if let Err(err) = res {
                        tracing::error!("server error: {err:#}");
                    }
                }
                _ = tokio::task::spawn_blocking(move || { let _ = stop_rx.recv(); }) => {
                    tracing::info!("Received SCM stop/shutdown signal");
                }
            }
        });

        let _ = status_handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: ServiceState::StopPending,
            controls_accepted: ServiceControlAccept::empty(),
            exit_code: ServiceExitCode::Win32(0),
            checkpoint: 1,
            wait_hint: Duration::from_secs(5),
            process_id: None,
        });

        crate::win_security::remove_helper_token(&crate::default_data_dir());

        let _ = status_handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: ServiceState::Stopped,
            controls_accepted: ServiceControlAccept::empty(),
            exit_code: ServiceExitCode::Win32(0),
            checkpoint: 0,
            wait_hint: Duration::default(),
            process_id: None,
        });

        Ok(())
    }
}
