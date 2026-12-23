//! O que a ilha Dev já tem em memória, como JSON para o servidor MCP (só leitura; nada é coletado aqui).
//! Processos, serviços, janelas e portas o app lê na hora, fora da UI (`frog-devland-win`).
use crate::{Nilo, docker, projects};
use frog_devland_i18n::m;
use serde_json::{Value, json};

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

fn gib(b: u64) -> f64 {
    (b as f64 / GIB * 100.0).round() / 100.0
}

fn pct(f: f32) -> f64 {
    (f64::from(f) * 1000.0).round() / 10.0
}

impl Nilo {
    /// Seção `which` (`system`, `wsl`, `docker`, `android`, `projects`, `cleanup`, `dev_tools`); `None` = desconhecida.
    pub fn mcp_snapshot(&self, which: &str) -> Option<Value> {
        Some(match which {
            "system" => match &self.last {
                Some(s) => json!({
                    "cpu_percent": pct(s.cpu),
                    "ram_gib": { "used": gib(s.ram.0), "total": gib(s.ram.1) },
                    "gpu_percent": s.gpu.map(pct),
                    "gpu_temp_c": s.gpu_temp,
                    "vram_gib": s.vram.map(|(used, total)| json!({ "used": gib(used), "total": total.map(gib) })),
                    "cpu_history_percent": self.cpu.ordered().iter().map(|x| pct(*x)).collect::<Vec<_>>(),
                    "note": m!("amostra de 1 s da ilha Dev; parada se as ilhas estão cobertas", "1 s sample from the Dev island; paused while the islands are covered"),
                }),
                None => json!({ "available": false, "note": m!("ilha Dev fechada ou ainda sem amostra", "Dev island closed or no sample yet") }),
            },
            "wsl" => {
                let s = self.last.as_ref();
                json!({
                    "enabled": self.eff.wsl,
                    "wsl1": self.eff.v1,
                    "distro": self.cfg.distro,
                    "vm_running": s.map(|s| s.wsl.running),
                    "distro_running": self.distro_up,
                    "vm_memory_gib": s.and_then(|s| s.wsl.mem).map(gib),
                    "wsl_version": self.dev.info.version,
                    "kernel": self.dev.info.kernel,
                    "memory_limit": self.dev.info.memory,
                    "networking": self.dev.info.networking,
                    "disk_used_gib": self.dev.used.map(gib),
                    "tools": self.dev.wsl_tools.as_ref().map(|v| v.iter().map(|t| json!({ "name": t.name, "version": t.version })).collect::<Vec<_>>()),
                })
            }
            "dev_tools" => json!({
                "windows_tools": self.dev.win_tools.as_ref().map(|v| v.iter().map(|t| json!({ "name": t.name, "version": t.version })).collect::<Vec<_>>()),
                "env": self.dev.env.as_ref().map(|v| v.iter().filter(|(k, _)| !k.eq_ignore_ascii_case("PATH")).map(|(k, v)| json!({ "name": k, "value": v })).collect::<Vec<_>>()),
            }),
            "docker" => {
                let backend = match self.eff.docker {
                    frog_devland_env::Docker::Windows(..) => "windows",
                    frog_devland_env::Docker::Wsl => "wsl",
                    frog_devland_env::Docker::Off => "off",
                };
                let mut v = self.docker_json();
                v["backend"] = json!(backend);
                v["engine"] = json!(self.eff.docker_cmd.as_ref().map(|c| c.engine.name().to_lowercase()));
                v
            }
            "android" => json!({
                "studio_open": self.android.studio,
                "sdk_found": self.android.env.as_ref().map(|e| e.sdk),
                "avds": self.android.env.as_ref().and_then(|e| e.avds.as_ref().ok()).map(|v| v.iter().map(|a| json!({ "name": a.name, "display": a.display, "api": a.api })).collect::<Vec<_>>()),
                "running": self.android.running.iter().map(|r| json!({ "name": r.name, "serial": r.serial, "booted": r.booted })).collect::<Vec<_>>(),
            }),
            "projects" => json!({
                "windows_root": self.cfg.projects,
                "wsl_root": self.cfg.projects_wsl,
                "side": match self.projects.side { projects::Side::Windows => "windows", projects::Side::Wsl => "wsl" },
                "listing": match &self.projects.list {
                    projects::Listing::Ready(v) => json!(v.iter().map(|e| json!({ "name": e.name, "git_branch": e.branch })).collect::<Vec<_>>()),
                    projects::Listing::Failed(e) => json!({ "error": e }),
                    _ => json!(null),
                },
                "note": m!("pasta aberta na aba Projetos (lida ao abrir a aba)", "folder open in the Projects tab (read when the tab opens)"),
            }),
            "cleanup" => json!({
                "package_caches_gib": self.cleanup.packs.as_ref().map(|v| v.iter().map(|(i, b)| json!({ "cache": crate::cleanup::PACKS[*i].name, "size": b.map(gib) })).collect::<Vec<_>>()),
                "disk_c_gib": self.cleanup.space.map(|(free, total)| json!({ "free": gib(free), "total": gib(total) })),
                "system_drive": self.cleanup.drive,
                "caches_gib": self.cleanup.caches.as_ref().map(|v| crate::cleanup::GROUPS.iter().zip(v).map(|(g, b)| json!({ "group": g.model_name(), "size": gib(*b) })).collect::<Vec<_>>()),
                "emulators_gib": self.cleanup.avds.as_ref().map(|v| v.iter().map(|(n, b)| json!({ "avd": n, "size": gib(*b) })).collect::<Vec<_>>()),
                "last_cleanup": self.cleanup.last_text,
                "note": m!("medido ao abrir a aba Limpeza", "measured when the Cleanup tab opens"),
            }),
            _ => return None,
        })
    }

    /// Lista de containers (ou o estado) como JSON.
    fn docker_json(&self) -> Value {
        match &self.docker.state {
                docker::State::Ready(v) => json!({
                    "containers": v.iter().map(|c| json!({
                        "id": c.id, "name": c.name, "image": c.image, "state": c.state, "status": c.status, "compose_project": c.project,
                        "ports": c.ports.iter().map(|p| json!({ "host": p.host, "container": p.inner, "proto": p.proto })).collect::<Vec<_>>(),
                    })).collect::<Vec<_>>(),
                }),
                docker::State::Loading => json!({ "state": m!("carregando", "loading") }),
                docker::State::Failed(e) => json!({ "state": m!("indisponível", "unavailable"), "reason": format!("{e:?}") }),
                #[allow(unreachable_patterns)]
                _ => json!({ "state": m!("desconhecido", "unknown") }),
        }
    }
}
