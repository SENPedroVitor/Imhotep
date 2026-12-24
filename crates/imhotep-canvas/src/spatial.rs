//! Cached world-space grid. Weak identities prevent stale hits after undo, layout or project changes.
use imhotep_core::{Document, NodeType};
use imhotep_layout::ComputedRect;
use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};
type Layout = HashMap<String, ComputedRect>;
#[derive(Default, Debug)]
pub struct SpatialIndex {
    doc: Weak<Document>,
    layout: Weak<Layout>,
    cells: HashMap<(i32, i32), Vec<usize>>,
    large: Vec<usize>,
}
fn cell(v: f64) -> i32 {
    (v / 256.).floor() as i32
}
impl SpatialIndex {
    fn rebuild(&mut self, doc: &Arc<Document>, layout: &Arc<Layout>) {
        self.doc = Arc::downgrade(doc);
        self.layout = Arc::downgrade(layout);
        self.cells.clear();
        self.large.clear();
        for (i, n) in doc.nodes.iter().enumerate() {
            if n.locked || !n.visible {
                continue;
            }
            let Some(r) = layout.get(&n.id) else { continue };
            let (x, y, u, v) = (cell(r.x), cell(r.y), cell(r.right()), cell(r.bottom()));
            if u.abs_diff(x)
                .saturating_add(1)
                .saturating_mul(v.abs_diff(y).saturating_add(1))
                > 128
            {
                self.large.push(i);
                continue;
            }
            for a in x..=u {
                for b in y..=v {
                    self.cells.entry((a, b)).or_default().push(i)
                }
            }
        }
    }
    pub fn hit(
        &mut self,
        doc: &Arc<Document>,
        layout: &Arc<Layout>,
        page: &str,
        wx: f64,
        wy: f64,
        deep: bool,
    ) -> Option<String> {
        if !self.doc.ptr_eq(&Arc::downgrade(doc)) || !self.layout.ptr_eq(&Arc::downgrade(layout)) {
            self.rebuild(doc, layout)
        }
        self.cells
            .get(&(cell(wx), cell(wy)))
            .into_iter()
            .flatten()
            .chain(&self.large)
            .copied()
            .filter(|&i| {
                let n = &doc.nodes[i];
                n.page_id.as_deref().unwrap_or("page-1") == page && layout[&n.id].contains(wx, wy)
            })
            .max_by_key(|&i| (!deep && doc.nodes[i].node_type != NodeType::Frame, i))
            .map(|i| doc.nodes[i].id.clone())
    }
}
#[test]
fn grid_matches_scan_and_invalidates() {
    let mut index = SpatialIndex::default();
    let mut doc = Arc::new(Document::sample_studio());
    for _ in 0..2 {
        let layout = Arc::new(imhotep_layout::compute_layout(&doc));
        for deep in [true, false] {
            for x in (-512..1500).step_by(32) {
                for y in (-256..1024).step_by(64) {
                    assert_eq!(
                        index.hit(&doc, &layout, "page-1", x as f64, y as f64, deep),
                        crate::interaction::hit_test_node(
                            &doc, &layout, "page-1", x as f64, y as f64, deep
                        )
                    );
                }
            }
        }
        let root = &mut Arc::make_mut(&mut doc).nodes[0];
        root.x = -256.;
        root.width = 50000.;
        root.height = 2000.;
    }
}
