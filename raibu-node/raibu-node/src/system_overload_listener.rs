use sysinfo::System;
use tokio::{
    sync::watch,
    time::{interval, sleep, Duration, Interval, Sleep},
};
use tracing::{info, warn};

pub struct SystemOverloadListenerBuilder {
    system: System,
    not_ready_till: Sleep,
}

impl SystemOverloadListenerBuilder {
    pub async fn ready(self) -> SystemOverloadListener {
        self.not_ready_till.await;

        let (sender, _) = watch::channel(false);

        SystemOverloadListener {
            system: self.system,
            update_interval: interval(Duration::from_secs(10)),
            sender,
        }
    }
}

pub struct SystemOverloadListener {
    system: System,
    update_interval: Interval,
    sender: watch::Sender<bool>,
}

impl SystemOverloadListener {
    pub fn builder() -> SystemOverloadListenerBuilder {
        SystemOverloadListenerBuilder {
            system: sysinfo::System::new(),
            not_ready_till: sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL),
        }
    }

    pub fn is_overloaded(&self) -> watch::Receiver<bool> {
        self.sender.subscribe()
    }

    pub async fn update(&mut self) {
        // I guess this is kinda racy? People could acquire a bunch of connections and resources within this window?
        // But like... what am I supposed to do? Refresh after every single allocation? Whatever.
        self.update_interval.tick().await;

        self.refresh();

        let previous_is_overloaded = *self.sender.borrow();
        if self.is_cpu_overloaded() && !previous_is_overloaded {
            warn!("Rejecting connections because CPU utilization is too high");

            self.sender.send_replace(true);
        } else if self.is_ram_overloaded() {
            warn!("Rejecting connections because RAM utilization is too high");

            self.sender.send_replace(true);
        } else if previous_is_overloaded {
            info!(
                "Accepting connections again because RAM and CPU utilization are within tolerances"
            );

            self.sender.send_replace(false);
        }
    }

    fn refresh(&mut self) {
        let refresh_kind = sysinfo::RefreshKind::new()
            .with_cpu(sysinfo::CpuRefreshKind::new().with_cpu_usage())
            .with_memory(sysinfo::MemoryRefreshKind::new().with_ram());

        self.system.refresh_specifics(refresh_kind);
    }

    fn is_cpu_overloaded(&self) -> bool {
        self.system.global_cpu_info().cpu_usage() > 90.0
    }

    #[allow(clippy::cast_precision_loss)]
    fn is_ram_overloaded(&self) -> bool {
        (self.system.available_memory() as f64 / self.system.total_memory() as f64) > 0.90
    }
}
