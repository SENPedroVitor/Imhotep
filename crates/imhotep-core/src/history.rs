use crate::model::Document;

/// Fast in-memory Undo/Redo stack with bounded capacity.
#[derive(Debug, Clone)]
pub struct HistoryStack {
    past: Vec<Document>,
    future: Vec<Document>,
    max_entries: usize,
}

impl Default for HistoryStack {
    fn default() -> Self {
        Self::new(150)
    }
}

impl HistoryStack {
    pub fn new(max_entries: usize) -> Self {
        Self {
            past: Vec::new(),
            future: Vec::new(),
            max_entries: max_entries.max(10),
        }
    }

    pub fn push_snapshot(&mut self, previous: Document) {
        if self.past.last().is_some_and(|last| last == &previous) {
            return;
        }
        self.past.push(previous);
        if self.past.len() > self.max_entries {
            self.past.remove(0);
        }
        self.future.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn undo(&mut self, current: Document) -> Option<Document> {
        let prev = self.past.pop()?;
        self.future.push(current);
        Some(prev)
    }

    pub fn redo(&mut self, current: Document) -> Option<Document> {
        let next = self.future.pop()?;
        self.past.push(current);
        Some(next)
    }

    pub fn clear(&mut self) {
        self.past.clear();
        self.future.clear();
    }
}
