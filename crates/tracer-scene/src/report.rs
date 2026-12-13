//! The "what I understood" report: everything not understood, not supported
//! yet, stood in for, or invented. Input is never dropped silently.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// The file can't be used as written.
    Error,
    /// A word or key the system doesn't know.
    Unknown,
    /// Understood, but the feature isn't built yet.
    NotYet,
    /// An unknown thing rendered as a stand-in shape.
    Placeholder,
    /// Not in the file; filled in by defaults.
    Invented,
    /// Conflicts and other things worth knowing.
    Warning,
}

impl Kind {
    fn heading(self) -> &'static str {
        match self {
            Kind::Error => "errors",
            Kind::Unknown => "not understood",
            Kind::NotYet => "understood, not supported yet",
            Kind::Placeholder => "placeholders",
            Kind::Invented => "invented (not in the file)",
            Kind::Warning => "warnings",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub kind: Kind,
    /// Where in the file, like `objects[2].color`.
    pub at: String,
    pub message: String,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub entries: Vec<Entry>,
}

impl Report {
    pub fn push(&mut self, kind: Kind, at: impl Into<String>, message: impl Into<String>) {
        self.entries.push(Entry {
            kind,
            at: at.into(),
            message: message.into(),
        });
    }

    pub fn has_errors(&self) -> bool {
        self.entries.iter().any(|e| e.kind == Kind::Error)
    }

    pub fn of(&self, kind: Kind) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |e| e.kind == kind)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.entries.is_empty() {
            return writeln!(f, "everything in the file was understood");
        }
        let mut kinds: Vec<Kind> = self.entries.iter().map(|e| e.kind).collect();
        kinds.sort();
        kinds.dedup();
        for kind in kinds {
            writeln!(f, "{}:", kind.heading())?;
            for e in self.of(kind) {
                if e.at.is_empty() {
                    writeln!(f, "  - {}", e.message)?;
                } else {
                    writeln!(f, "  - {}: {}", e.at, e.message)?;
                }
            }
        }
        Ok(())
    }
}
