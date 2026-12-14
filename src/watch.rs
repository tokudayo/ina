//! Watching folders, from a thread of its own: on macOS each change to what is watched restarts
//! the whole event stream, which waits on the system for most of a tenth of a second.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};

use notify::{RecursiveMode, Watcher};

/// What the watcher has to say.
pub enum Heard {
    Changed(notify::Event),
    /// Watching again after a restart; what changed during it went unseen.
    Resumed,
}

enum Op {
    Add(PathBuf),
    Remove(PathBuf),
}

pub struct Watch {
    ops: Sender<Op>,
    /// What was asked to be watched.
    watched: Vec<PathBuf>,
}

impl Watch {
    /// `heard` is told on the watcher's own thread.
    pub fn start(heard: impl Fn(Heard) + Send + Sync + 'static) -> Watch {
        let heard = std::sync::Arc::new(heard);
        let (ops, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("ina watch".into()).spawn(move || {
            let told = heard.clone();
            let Ok(mut w) = notify::recommended_watcher(move |e: notify::Result<notify::Event>| {
                if let Ok(e) = e {
                    told(Heard::Changed(e));
                }
            }) else { return };
            // What was asked meanwhile takes one restart.
            while let Ok(op) = rx.recv() {
                let mut paths = w.paths_mut();
                for op in std::iter::once(op).chain(rx.try_iter()) {
                    // A folder gone already needs no watching.
                    let _ = match op {
                        Op::Add(p) => paths.add(&p, RecursiveMode::Recursive),
                        Op::Remove(p) => paths.remove(&p),
                    };
                }
                if let Err(e) = paths.commit() {
                    eprintln!("ina: watching: {e}");
                }
                heard(Heard::Resumed);
            }
        });
        if let Err(e) = spawned {
            eprintln!("ina: watching: {e}");
        }
        Watch { ops, watched: Vec::new() }
    }

    pub fn add(&mut self, path: PathBuf) {
        if !self.watched.contains(&path) && self.ops.send(Op::Add(path.clone())).is_ok() {
            self.watched.push(path);
        }
    }

    /// Stops watching what `keep` says no to.
    pub fn retain(&mut self, keep: impl Fn(&Path) -> bool) {
        let ops = &self.ops;
        self.watched.retain(|p| {
            let stays = keep(p);
            if !stays {
                let _ = ops.send(Op::Remove(p.clone()));
            }
            stays
        });
    }
}
