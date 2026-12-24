//! Who may write news, and who may see a hidden item.

use axum::extract::FromRef;

use super::repository::{self, NewNews, NewsPatch, NewsRecord};
use crate::error::{Error, Result};
use crate::modules::identity::IdentityService;
use crate::state::AppState;
use crate::util::ids::ulid;

#[derive(Clone)]
pub struct NewsService {
    app: AppState,
    identity: IdentityService,
}

impl FromRef<AppState> for NewsService {
    fn from_ref(app: &AppState) -> Self {
        Self { app: app.clone(), identity: IdentityService::from_ref(app) }
    }
}

/// What a caller changes. Nothing leaves a value alone.
pub struct Edit {
    pub title: Option<String>,
    pub summary: Option<String>,
    pub body: Option<String>,
    pub hidden: Option<bool>,
}

fn no_such_news() -> Error {
    Error::not_found("news_not_found", "No such news item.")
}

impl NewsService {
    /// Whether an account is on the list of authors. There is no staff role, so the list
    /// is all there is between signing in and publishing on the front page.
    async fn is_author(&self, account_id: &str) -> Result<bool> {
        let account = self.identity.require_account(account_id).await?;
        Ok(self.app.config.news_authors.contains(&account.handle))
    }

    /// Refuses an account that may not write. Called before the body is looked at.
    pub async fn assert_author(&self, account_id: &str) -> Result<()> {
        if self.is_author(account_id).await? {
            return Ok(());
        }
        Err(Error::forbidden("not_a_news_author", "This account may not write news. Add its handle to NEWS_AUTHORS."))
    }

    pub async fn create(&self, new: NewNews) -> Result<NewsRecord> {
        let id = ulid();
        repository::insert_news(&self.app.db, &id, new, self.app.now()).await?;
        self.find(&id).await
    }

    /// An item as one reader may see it. A hidden one is missing for everybody but its
    /// author and the people on the list, so that nobody learns of it by being refused.
    pub async fn read(&self, id: &str, reader: Option<&str>) -> Result<NewsRecord> {
        let news = self.find(id).await?;
        let may_see = match reader {
            _ if news.hidden_at.is_none() => true,
            None => false,
            Some(reader) => news.author_account_id == reader || self.is_author(reader).await?,
        };
        if may_see { Ok(news) } else { Err(no_such_news()) }
    }

    pub async fn list(&self, limit: i64, cursor: Option<&str>, reader: Option<&str>) -> Result<Vec<NewsRecord>> {
        let include_hidden = match reader {
            Some(reader) => self.is_author(reader).await?,
            None => false,
        };
        Ok(repository::list(&self.app.db, limit, cursor, include_hidden).await?)
    }

    /// An item that belongs to this account, for changing it.
    pub async fn own(&self, id: &str, account_id: &str) -> Result<NewsRecord> {
        let news = self.find(id).await?;
        if news.author_account_id == account_id {
            return Ok(news);
        }
        Err(Error::forbidden("not_the_author", "Only the author of a news item may change it."))
    }

    pub async fn edit(&self, id: &str, edit: Edit) -> Result<NewsRecord> {
        let now = self.app.now();
        let hidden_at = edit.hidden.map(|hidden| hidden.then_some(now));
        let patch = NewsPatch { title: edit.title, summary: edit.summary, body: edit.body, hidden_at };
        repository::change(&self.app.db, id, patch, now).await?;
        self.find(id).await
    }

    pub async fn delete(&self, id: &str) -> Result<()> {
        Ok(repository::delete(&self.app.db, id).await?)
    }

    async fn find(&self, id: &str) -> Result<NewsRecord> {
        repository::find(&self.app.db, id).await?.ok_or_else(no_such_news)
    }
}
