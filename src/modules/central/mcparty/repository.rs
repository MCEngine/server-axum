//! Every statement of the MCParty family.
//!
//! A change of a party first writes its row in `mcparty_parties`, so two changes of one
//! party wait for each other on every database.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, Tx, insert, is_unique_violation, sql};
use crate::util::clock::Timestamp;

/// What became of a change. Anything but `Done` changed nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Done,
    NameTaken,
    InParty,
    Full,
    /// The party, its leader or its members are not what the change needs.
    Changed,
}

#[derive(Debug, Serialize)]
pub struct Member {
    pub player: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct Party {
    pub id: String,
    pub name: String,
    pub leader: String,
    pub members: Vec<Member>,
}

/// What finds parties.
pub enum Filter {
    Player(String),
    Name(String),
    Part(String, i64),
}

#[derive(Deserialize)]
struct Row {
    party_id: String,
    name: String,
    leader: String,
    player: String,
    player_name: String,
}

pub async fn find(db: &Db, filter: Filter) -> Result<Vec<Party>, Error> {
    let query = sql("select p.party_id, p.name, p.leader, m.player, m.player_name from (");
    let query = match filter {
        Filter::Player(player) => query.push("select party_id from mcparty_members where player = ?").bind(player),
        Filter::Name(name) => query.push("select party_id from mcparty_parties where name = ?").bind(name),
        Filter::Part(part, limit) => {
            let part = part.replace('!', "!!").replace('%', "!%").replace('_', "!_");
            query
                .push("select party_id from mcparty_parties where name like ? escape '!' order by name limit ?")
                .bind(format!("%{part}%"))
                .bind(limit)
        }
    };
    let query = query
        .push(") f join mcparty_parties p on p.party_id = f.party_id")
        .push(" join mcparty_members m on m.party_id = p.party_id order by p.name, m.player_name");
    let mut parties: Vec<Party> = Vec::new();
    for row in db.fetch_all::<Row>(query).await? {
        let member = Member { player: row.player, name: row.player_name };
        match parties.last_mut().filter(|party| party.id == row.party_id) {
            Some(party) => party.members.push(member),
            None => {
                parties.push(Party { id: row.party_id, name: row.name, leader: row.leader, members: vec![member] });
            }
        }
    }
    Ok(parties)
}

pub async fn create(db: &Db, id: &str, name: &str, leader: Member, at: Timestamp) -> Result<Outcome, Error> {
    let player = leader.player.clone();
    let tx = db.begin().await?;
    let party = insert("mcparty_parties")
        .set("party_id", id)
        .set("name", name)
        .set("leader", &leader.player)
        .set("created_at", at);
    let written = match tx.execute(party).await {
        Ok(_) => add(&tx, id, leader, at).await,
        Err(error) => Err(error),
    };
    match written {
        Ok(()) => tx.commit().await.map(|()| Outcome::Done),
        Err(error) if is_unique_violation(&error) => {
            drop(tx);
            Ok(if is_member(db, &player).await? { Outcome::InParty } else { Outcome::NameTaken })
        }
        Err(error) => Err(error),
    }
}

pub async fn rename(db: &Db, id: &str, leader: &str, name: &str) -> Result<Outcome, Error> {
    let rename = sql("update mcparty_parties set name = ? where party_id = ? and leader = ?");
    match db.execute(rename.bind(name).bind(id).bind(leader)).await {
        Err(error) if is_unique_violation(&error) => Ok(Outcome::NameTaken),
        rows => rows.map(done),
    }
}

pub async fn join(db: &Db, id: &str, player: Member, max_members: i64, at: Timestamp) -> Result<Outcome, Error> {
    let tx = db.begin().await?;
    if tx.execute(sql("update mcparty_parties set leader = leader where party_id = ?").bind(id)).await? == 0 {
        return Ok(Outcome::Changed);
    }
    if is_member(&tx, &player.player).await? {
        return Ok(Outcome::InParty);
    }
    if count(&tx, sql("select count(*) as rows_found from mcparty_members where party_id = ?").bind(id)).await?
        >= max_members
    {
        return Ok(Outcome::Full);
    }
    match add(&tx, id, player, at).await {
        Ok(()) => tx.commit().await.map(|()| Outcome::Done),
        Err(error) if is_unique_violation(&error) => Ok(Outcome::InParty),
        Err(error) => Err(error),
    }
}

/// Takes a member out. The leader stays.
pub async fn leave(db: &Db, id: &str, player: &str) -> Result<Outcome, Error> {
    let tx = db.begin().await?;
    let lock = sql("update mcparty_parties set leader = leader where party_id = ? and leader <> ?");
    if tx.execute(lock.bind(id).bind(player)).await? == 0 {
        return Ok(Outcome::Changed);
    }
    let leave = sql("delete from mcparty_members where party_id = ? and player = ?");
    let outcome = done(tx.execute(leave.bind(id).bind(player)).await?);
    tx.commit().await?;
    Ok(outcome)
}

pub async fn transfer(db: &Db, id: &str, leader: &str, member: &str) -> Result<Outcome, Error> {
    let tx = db.begin().await?;
    let transfer = sql("update mcparty_parties set leader = ? where party_id = ? and leader = ?");
    if tx.execute(transfer.bind(member).bind(id).bind(leader)).await? == 0 {
        return Ok(Outcome::Changed);
    }
    let member = sql("select count(*) as rows_found from mcparty_members where party_id = ? and player = ?")
        .bind(id)
        .bind(member);
    if count(&tx, member).await? == 0 {
        return Ok(Outcome::Changed);
    }
    tx.commit().await?;
    Ok(Outcome::Done)
}

/// Deletes a party and remembers that its leader gets its items.
pub async fn disband(db: &Db, id: &str, leader: &str, at: Timestamp) -> Result<Outcome, Error> {
    let tx = db.begin().await?;
    let lock = sql("update mcparty_parties set leader = leader where party_id = ? and leader = ?");
    if tx.execute(lock.bind(id).bind(leader)).await? == 0 {
        return Ok(Outcome::Changed);
    }
    let heir = insert("mcparty_returns").set("party_id", id).set("heir", leader).set("created_at", at);
    tx.execute(heir).await?;
    tx.execute(sql("delete from mcparty_members where party_id = ?").bind(id)).await?;
    tx.execute(sql("delete from mcparty_parties where party_id = ?").bind(id)).await?;
    tx.commit().await?;
    Ok(Outcome::Done)
}

pub async fn rename_player(db: &Db, player: &str, name: &str) -> Result<(), Error> {
    let rename = sql("update mcparty_members set player_name = ? where player = ?");
    db.execute(rename.bind(name).bind(player)).await.map(drop)
}

#[derive(Deserialize)]
pub struct ItemReturn {
    pub party_id: String,
    pub heir: String,
}

pub async fn returns(db: &Db, heirs: Vec<String>) -> Result<Vec<ItemReturn>, Error> {
    db.fetch_all(sql("select party_id, heir from mcparty_returns where heir in ").push_list(heirs)).await
}

pub async fn finish_return(db: &Db, id: &str) -> Result<(), Error> {
    db.execute(sql("delete from mcparty_returns where party_id = ?").bind(id)).await.map(drop)
}

async fn add(tx: &Tx, id: &str, member: Member, at: Timestamp) -> Result<(), Error> {
    let row = insert("mcparty_members")
        .set("player", member.player)
        .set("player_name", member.name)
        .set("party_id", id)
        .set("joined_at", at);
    tx.execute(row).await.map(drop)
}

async fn is_member(db: &Db, player: &str) -> Result<bool, Error> {
    let member = sql("select count(*) as rows_found from mcparty_members where player = ?").bind(player);
    Ok(count(db, member).await? > 0)
}

#[derive(Deserialize)]
struct Count {
    rows_found: i64,
}

async fn count(db: &Db, query: crate::db::Sql) -> Result<i64, Error> {
    Ok(db.fetch_one::<Count>(query).await?.rows_found)
}

fn done(rows: u64) -> Outcome {
    if rows == 0 { Outcome::Changed } else { Outcome::Done }
}
