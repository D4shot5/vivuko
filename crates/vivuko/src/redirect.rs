use vivuko_diag::Status;

/// A redirect response value: where to go and the status to answer with.
///
/// A value, not a panic: return it from a handler like any other response.
///
/// ```
/// let to = vivuko::redirect("/posts");
/// assert_eq!(to.location(), "/posts");
/// assert_eq!(to.status(), vivuko::Status::SEE_OTHER);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redirect {
    location: String,
    status: Status,
}

impl Redirect {
    /// The `Location` the response points at.
    ///
    /// ```
    /// assert_eq!(vivuko::redirect("/posts/42").location(), "/posts/42");
    /// ```
    #[must_use]
    pub fn location(&self) -> &str {
        &self.location
    }

    /// The status the response answers with.
    ///
    /// ```
    /// assert_eq!(vivuko::redirect("/").status().as_u16(), 303);
    /// ```
    #[must_use]
    pub fn status(&self) -> Status {
        self.status
    }
}

/// Redirects with `303 See Other`, the answer after a form or action, so the browser follows with a `GET`.
///
/// ```
/// fn delete_post() -> vivuko::Result<vivuko::Redirect> {
///     Ok(vivuko::redirect("/posts"))
/// }
/// assert_eq!(delete_post().map(|to| to.location().to_owned()).ok().as_deref(), Some("/posts"));
/// ```
#[must_use]
pub fn redirect(to: impl Into<String>) -> Redirect {
    Redirect {
        location: to.into(),
        status: Status::SEE_OTHER,
    }
}

#[cfg(test)]
mod tests {
    use vivuko_diag::Status;

    use super::redirect;

    #[test]
    fn redirect_answers_see_other_at_the_given_location() {
        let to = redirect(String::from("/posts?page=2"));

        assert_eq!(to.location(), "/posts?page=2");
        assert_eq!(to.status(), Status::SEE_OTHER);
    }
}
