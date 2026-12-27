use std::ops::Deref;

use crate::{
    error::{Error, Result},
    words::words,
};

words! {
    /// What a person may do in a workspace. Each role includes the ones before it.
    Role { Viewer = "viewer", Editor = "editor", Owner = "owner" }

    /// What a token may do at most, whatever its person may do.
    Access { Read = "read", Write = "write" }
}

/// Who is asking, in which workspace, and with what rights. The browser and
/// every AI become this before anything else looks at a request.
#[derive(Debug, Clone)]
pub struct Caller {
    pub user_id: i64,
    pub username: String,
    pub workspace_id: i64,
    pub role: Role,
    /// Set when an AI or another program is calling.
    pub token: Option<TokenUse>,
}

#[derive(Debug, Clone)]
pub struct TokenUse {
    pub id: i64,
    pub name: String,
    pub access: Access,
    pub sensitive: bool,
}

impl Caller {
    /// The name of the token, or nothing when the person is at the browser.
    pub fn via(&self) -> &str {
        self.token.as_ref().map_or("", |token| token.name.as_str())
    }

    /// For what describes a project: map, Varchive, Vardrobe, reports and progress.
    pub fn must_write(&self) -> Result<()> {
        if self.role < Role::Editor {
            return Err(Error::Forbidden("your role in this workspace only allows reading"));
        }
        if self.token.as_ref().is_some_and(|token| token.access == Access::Read) {
            return Err(Error::Forbidden("this token only allows reading"));
        }
        Ok(())
    }

    /// For what tells an AI what to do: rules, skills, plans and routines. An
    /// AI that could change these could steer every other one, so it cannot.
    pub fn must_steer(&self) -> Result<()> {
        if self.token.is_some() {
            return Err(Error::Forbidden(
                "only a person can change rules, skills, plans and routines; use `suggest` instead",
            ));
        }
        self.must_write()
    }

    /// For what cannot be undone, such as deleting a project, and for who is in
    /// the workspace.
    pub fn must_own(&self) -> Result<()> {
        self.must_steer()?;
        if self.role < Role::Owner {
            return Err(Error::Forbidden("only an owner of this workspace can do that"));
        }
        Ok(())
    }

    pub fn sees_sensitive(&self) -> bool {
        self.role >= Role::Editor && self.token.as_ref().is_none_or(|token| token.sensitive)
    }

    #[cfg(test)]
    pub fn for_tests(workspace_id: i64) -> Self {
        Self { user_id: 1, username: "vera".into(), workspace_id, role: Role::Owner, token: None }
    }
}

/// A signed-in person at the browser.
#[derive(Debug, Clone)]
pub struct Person {
    pub caller: Caller,
    pub session_id: i64,
}

impl Deref for Person {
    type Target = Caller;

    fn deref(&self) -> &Caller {
        &self.caller
    }
}

/// An AI or another program with a token.
#[derive(Debug, Clone)]
pub struct Agent(pub Caller);

impl Deref for Agent {
    type Target = Caller;

    fn deref(&self) -> &Caller {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caller(role: Role, token: Option<(Access, bool)>) -> Caller {
        Caller {
            role,
            token: token.map(|(access, sensitive)| TokenUse {
                id: 1,
                name: "Claude".into(),
                access,
                sensitive,
            }),
            ..Caller::for_tests(1)
        }
    }

    #[test]
    fn a_token_never_has_more_rights_than_its_person() {
        for (caller, write, steer, own, sensitive) in [
            (caller(Role::Viewer, None), false, false, false, false),
            (caller(Role::Editor, None), true, true, false, true),
            (caller(Role::Owner, None), true, true, true, true),
            (caller(Role::Viewer, Some((Access::Write, true))), false, false, false, false),
            (caller(Role::Owner, Some((Access::Read, false))), false, false, false, false),
            (caller(Role::Owner, Some((Access::Write, false))), true, false, false, false),
            (caller(Role::Owner, Some((Access::Write, true))), true, false, false, true),
        ] {
            assert_eq!(caller.must_write().is_ok(), write, "{caller:?}");
            assert_eq!(caller.must_steer().is_ok(), steer, "{caller:?}");
            assert_eq!(caller.must_own().is_ok(), own, "{caller:?}");
            assert_eq!(caller.sees_sensitive(), sensitive, "{caller:?}");
        }
    }
}
