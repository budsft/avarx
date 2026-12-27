//! What the values in a piece of code are, as far as the code says so itself:
//! `db: Database`, `store := NewStore()`. Python and Go say it often, and then
//! `db.find()` leads to one certain method, however many share its name.
//!
//! A path is what an expression names, part by part: `store.New(url).Find` is
//! `store`, `New()`, `Find`. The same form says what a value is, namely what
//! comes out of the path. `resolve/follow.rs` goes along it.

use std::collections::HashMap;

pub type Path = Vec<String>;

/// The names that a function gives to its own values. They hide those outside.
#[derive(Default)]
pub struct Values(HashMap<String, Value>);

#[derive(Default)]
struct Value {
    /// Nothing, if the code does not say, or says different things.
    what: Option<Path>,
    /// Whether anything was said about it yet.
    told: bool,
    /// Whether it was declared, so that what is put into it changes nothing.
    declared: bool,
}

impl Values {
    pub fn add(&mut self, name: &str) {
        self.0.entry(name.to_owned()).or_default();
    }

    pub fn remove(&mut self, name: &str) {
        self.0.remove(name);
    }

    pub fn declare(&mut self, name: &str, what: Option<Path>) {
        self.0.insert(name.to_owned(), Value { what, told: true, declared: true });
    }

    pub fn assign(&mut self, name: &str, what: Option<Path>) {
        let value = self.0.entry(name.to_owned()).or_default();
        if !value.declared {
            value.what = what.filter(|what| !value.told || value.what.as_ref() == Some(what));
            value.told = true;
        }
    }

    /// Where a path that begins with this name really begins. Nothing, if it is
    /// a value of which only the name is known.
    pub fn begin(&self, name: &str) -> Option<Path> {
        self.0.get(name).map_or_else(|| Some(vec![name.to_owned()]), |value| value.what.clone())
    }

    /// Those of which it is known what they are.
    pub fn known(self) -> impl Iterator<Item = (String, Path)> {
        self.0.into_iter().filter_map(|(name, value)| Some((name, value.what?)))
    }
}

/// A path while it is read, which goes from its last part to its first.
#[derive(Default)]
pub struct Chain {
    parts: Path,
    /// Whether what comes next is called.
    called: bool,
}

impl Chain {
    pub fn call(&mut self) {
        self.called = true;
    }

    pub fn part(&mut self, name: &str) {
        let end = if std::mem::take(&mut self.called) { "()" } else { "" };
        self.parts.push(format!("{name}{end}"));
    }

    /// The whole path, now that its beginning is known.
    pub fn after(self, mut path: Path) -> Path {
        if self.called
            && let Some(last) = path.last_mut().filter(|last| !last.ends_with("()"))
        {
            last.push_str("()");
        }
        path.extend(self.parts.into_iter().rev());
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_only_known_if_the_code_says_one_thing() {
        let path = |text: &str| Some(vec![text.to_owned()]);
        let mut values = Values::default();
        values.add("later");
        values.assign("db", path("Database()"));
        values.assign("either", path("Database()"));
        values.assign("either", path("Cache()"));
        values.declare("user", path("User"));
        values.assign("user", None);
        assert_eq!(values.begin("db"), path("Database()"));
        assert_eq!(values.begin("user"), path("User"));
        assert_eq!(values.begin("elsewhere"), path("elsewhere"));
        assert_eq!((values.begin("either"), values.begin("later")), (None, None));
    }
}
