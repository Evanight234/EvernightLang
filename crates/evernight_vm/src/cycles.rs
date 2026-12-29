//! Trial deletion untuk siklus Rc. Referensi dari host atau tipe yang tidak
//! ditelusuri selalu dihitung sebagai akar hidup. Tidak ada pointer unsafe.
use crate::value::*;
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::{Rc, Weak},
};

type Node = Rc<dyn Trace>;
pub(crate) trait Trace {
    fn edges(&self, out: &mut Vec<Node>) -> Option<()>;
    fn detach(&self) {}
}
fn edge(v: &Value, out: &mut Vec<Node>) {
    match v {
        Value::Daftar(x) => out.push(x.clone()),
        Value::Kamus(x) => out.push(x.clone()),
        Value::Fungsi(x) => out.push(x.clone()),
        Value::MetodeAsli { target, .. } => edge(target, out),
        _ => {}
    }
}
impl Trace for RefCell<GlobalEnv> {
    fn edges(&self, out: &mut Vec<Node>) -> Option<()> {
        for v in self.try_borrow().ok()?.values.values() {
            edge(v, out)
        }
        Some(())
    }
    fn detach(&self) {
        self.borrow_mut().values.clear()
    }
}
impl Trace for ClosureObj {
    fn edges(&self, out: &mut Vec<Node>) -> Option<()> {
        if let Some(g) = &self.globals {
            out.push(g.clone())
        }
        for u in &self.upvalues {
            out.push(u.clone())
        }
        Some(())
    }
}
impl Trace for RefCell<UpvalueObj> {
    fn edges(&self, out: &mut Vec<Node>) -> Option<()> {
        if let UpvalueObj::Tertutup(v) = &*self.try_borrow().ok()? {
            edge(v, out)
        }
        Some(())
    }
    fn detach(&self) {
        *self.borrow_mut() = UpvalueObj::Tertutup(Value::Kosong)
    }
}
impl Trace for RefCell<Vec<Value>> {
    fn edges(&self, out: &mut Vec<Node>) -> Option<()> {
        for v in self.try_borrow().ok()?.iter() {
            edge(v, out)
        }
        Some(())
    }
    fn detach(&self) {
        self.borrow_mut().clear()
    }
}
impl Trace for RefCell<HashMap<String, Value>> {
    fn edges(&self, out: &mut Vec<Node>) -> Option<()> {
        for v in self.try_borrow().ok()?.values() {
            edge(v, out)
        }
        Some(())
    }
    fn detach(&self) {
        self.borrow_mut().clear()
    }
}
#[derive(Default)]
pub(crate) struct Cycles {
    watched: HashMap<usize, Weak<dyn Trace>>,
    next: usize,
}
impl Cycles {
    pub fn watch<T: Trace + 'static>(&mut self, x: &Rc<T>) {
        self.watched
            .entry(Rc::as_ptr(x) as usize)
            .or_insert_with(|| Rc::downgrade(x) as Weak<dyn Trace>);
        if self.watched.len() >= self.next.max(4096) {
            self.collect();
        }
    }
    pub fn collect(&mut self) {
        self.watched.retain(|_, w| w.strong_count() > 0);
        if !self.watched.is_empty() {
            self.sweep();
        }
        self.watched.retain(|_, w| w.strong_count() > 0);
        self.next = self.watched.len().saturating_mul(2).max(4096);
    }
    fn sweep(&self) {
        let mut nodes = Vec::new();
        let mut ids = HashMap::new();
        let add = |n: Node, nodes: &mut Vec<Node>, ids: &mut HashMap<usize, usize>| {
            *ids.entry(Rc::as_ptr(&n) as *const () as usize)
                .or_insert_with(|| {
                    let i = nodes.len();
                    nodes.push(n);
                    i
                })
        };
        for n in self.watched.values().filter_map(Weak::upgrade) {
            add(n, &mut nodes, &mut ids);
        }
        let mut edges = Vec::new();
        let mut tmp = Vec::new();
        while edges.len() < nodes.len() {
            // Tunda seluruh siklus jika ada pinjaman eksklusif aktif.
            if nodes[edges.len()].edges(&mut tmp).is_none() {
                return;
            }
            edges.push(
                tmp.drain(..)
                    .map(|n| add(n, &mut nodes, &mut ids))
                    .collect::<Vec<_>>(),
            );
        }
        // Satu pemilik sementara dari nodes, sisanya sisi internal atau akar eksternal.
        let mut incoming = vec![1usize; nodes.len()];
        for &j in edges.iter().flatten() {
            incoming[j] += 1;
        }
        let mut live = vec![false; nodes.len()];
        let mut todo = Vec::new();
        for (i, n) in nodes.iter().enumerate() {
            if Rc::strong_count(n) > incoming[i] {
                todo.push(i)
            }
        }
        while let Some(i) = todo.pop() {
            if !live[i] {
                live[i] = true;
                todo.extend(edges[i].iter().copied());
            }
        }
        for (i, n) in nodes.iter().enumerate() {
            if !live[i] {
                n.detach()
            }
        }
    }
}

#[cfg(test)]
impl Cycles {
    pub fn count(&self) -> usize {
        self.watched.len()
    }
}
