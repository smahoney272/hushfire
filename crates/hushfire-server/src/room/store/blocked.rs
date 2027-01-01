//! Blocks and thanks between the accounts of people in a room, in the database.

use std::collections::BTreeSet;

use hushfire_board::Board;
use uuid::Uuid;

use super::{Store, StoreError};
use crate::account::kudos;
use crate::account::protocol::Kudo;
use crate::friends;
use crate::kept::plays;
use crate::moderation::blocks;
use crate::played;
use crate::spaces::leagues;

impl Store {
    /// One account blocks another, known here as `name`.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn block(&self, by: Uuid, whom: Uuid, name: &str) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        blocks::block(&mut tx, &self.tenant, by, whom, name).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Notes what one account thanks another for.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn thank(
        &self,
        by: Uuid,
        whom: Uuid,
        kudos: &BTreeSet<Kudo>,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        kudos::give(&mut tx, &self.tenant, (by, whom), kudos).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Notes that these accounts, each with what they're called here, played a game together.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn note_played(&self, people: &[(Uuid, String)]) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        friends::played(&mut tx, &self.tenant, people).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Notes that a game with this setup is over, and which accounts played or ran it.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn note_setup(&self, board: &Board, accounts: &[Uuid]) -> Result<(), StoreError> {
        let setup = (board.game(), board.modifiers(), board.changes());
        let mut tx = self.begin().await?;
        plays::note(&mut tx, &self.tenant, setup, accounts).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Keeps one of the room's games for those who played it, or forgets it again.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub(crate) async fn keep_game(
        &self,
        number: i32,
        ended: Option<&played::Ended<'_>>,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        match ended {
            Some(ended) => {
                played::keep(&mut tx, &self.tenant, ended, self.keeping.minors_games).await?;
            }
            None => played::forget(&mut tx, &self.tenant, (self.room.as_str(), number)).await?,
        }
        tx.commit().await?;
        Ok(())
    }

    /// Counts one of the room's games in its league, with whether each account won, or takes it out again.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn count_in_league(
        &self,
        league: Uuid,
        number: i32,
        played: Option<&[(Uuid, bool)]>,
    ) -> Result<(), StoreError> {
        let room = self.room.as_str();
        let game = leagues::Game { room, number };
        let mut tx = self.begin().await?;
        match played {
            Some(played) => leagues::count(&mut tx, &self.tenant, league, game, played).await?,
            None => leagues::uncount(&mut tx, &self.tenant, league, game).await?,
        }
        tx.commit().await?;
        Ok(())
    }

    /// Which of `others` have a block between them and an account, whoever made it.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn blocks_between(
        &self,
        account: Uuid,
        others: &[Uuid],
    ) -> Result<Vec<Uuid>, StoreError> {
        let mut tx = self.begin().await?;
        let found = blocks::between(&mut tx, &self.tenant, account, others).await?;
        tx.commit().await?;
        Ok(found)
    }
}
