use parking_lot::Mutex;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::audit::{AuditLog, EventData, EventType};
use crate::backup;
use crate::config::Config;
use crate::crypto;
use crate::export::export_txt;
use crate::hosted::{HostedBlob, HostedStore};
use crate::identity_keys::{self, IdentityKeys};
use crate::cycle::{CycleConfig, CycleStore};
use crate::male_health::{MaleHealthConfig, MaleHealthStore};
use crate::person::{Gender, Person, PersonStore, PersonView};
use crate::store::{
    migrate_legacy_item, normalize_memo_fields, Broadcaster, ConflictNotice, LanShare,
    MemoCategory, MemoItem, MemoLifecycle, MemoPriority, MemoSpace, MemoStore, MemoVisibility,
};

#[derive(Debug, Clone)]
pub struct MemoView {
    pub id: String,
    pub title: String,
    pub content: String,
    /// 列表默认 false；`load_content` 后为 true。
    pub content_loaded: bool,
    pub deleted: bool,
    pub version: u64,
    pub node_id: String,
    pub visibility: MemoVisibility,
    pub space: MemoSpace,
    pub lan_share: LanShare,
    pub owner_fp: String,
    pub modified_at: String,
    pub lifecycle: MemoLifecycle,
    pub deleted_at: String,
    pub category: MemoCategory,
    pub due_date: String,
    pub end_date: String,
    pub remind_before_days: u32,
    pub remind_seen_for: String,
    pub done: bool,
    pub tags: Vec<String>,
    pub priority: MemoPriority,
}

/// 回收站宽限期（天）
pub const TRASH_RETENTION_DAYS: i64 = 30;

/// 备忘分类不上日历；空间/共享由 normalize 处理。
fn dates_for_save(category: MemoCategory, due: &str, end: &str) -> (String, String) {
    if category.bucket() == MemoCategory::Credentials {
        return (String::new(), String::new());
    }
    (due.to_string(), end.to_string())
}

#[derive(Debug, Clone)]
pub struct HistorySnapshot {
    pub title: String,
    pub content: String,
    pub version: u64,
    pub node_id: String,
    pub deleted: bool,
}

#[derive(Debug, Clone)]
pub struct HistoryEvent {
    pub seq: u64,
    pub time: String,
    pub event_type: String,
    /// 操作人员 id（可能为空）
    pub actor_person_id: String,
    /// 操作人员姓名快照
    pub actor_name: String,
    /// Author node of this version (after.node_id).
    pub author_node: String,
    /// Node that recorded this audit entry.
    pub record_node: String,
    /// Sync source peer; empty for local ops.
    pub source: String,
    pub before: Option<HistorySnapshot>,
    pub after: Option<HistorySnapshot>,
}

pub struct MemoService {
    cfg: Config,
    key: Zeroizing<Vec<u8>>,
    store: Arc<MemoStore>,
    person_store: Arc<PersonStore>,
    cycle_store: Arc<CycleStore>,
    male_health_store: Arc<MaleHealthStore>,
    hosted: Arc<HostedStore>,
    audit: Arc<AuditLog>,
    session_fp: String,
    session_alias: String,
    current_person_id: Mutex<Option<String>>,
    subs: Mutex<Vec<Box<dyn Fn() + Send + Sync>>>,
}

impl MemoService {
    pub fn new(
        cfg: Config,
        key: Zeroizing<Vec<u8>>,
        store: Arc<MemoStore>,
        person_store: Arc<PersonStore>,
        cycle_store: Arc<CycleStore>,
        male_health_store: Arc<MaleHealthStore>,
        hosted: Arc<HostedStore>,
        audit: Arc<AuditLog>,
        session_fp: String,
        session_alias: String,
    ) -> Arc<Self> {
        Arc::new(Self {
            cfg,
            key,
            store,
            person_store,
            cycle_store,
            male_health_store,
            hosted,
            audit,
            session_fp,
            session_alias,
            current_person_id: Mutex::new(None),
            subs: Mutex::new(Vec::new()),
        })
    }

    pub fn store(&self) -> Arc<MemoStore> {
        self.store.clone()
    }

    pub fn person_store(&self) -> Arc<PersonStore> {
        self.person_store.clone()
    }

    pub fn hosted_store(&self) -> Arc<HostedStore> {
        self.hosted.clone()
    }

    pub fn session_fp(&self) -> &str {
        &self.session_fp
    }

    pub fn session_alias(&self) -> &str {
        &self.session_alias
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    pub fn set_broadcaster(&self, bc: Arc<dyn Broadcaster>) {
        self.store.set_broadcaster(bc.clone());
        self.person_store.set_broadcaster(bc);
    }

    pub fn subscribe(&self, f: Box<dyn Fn() + Send + Sync>) {
        self.subs.lock().push(f);
    }

    fn fire(&self) {
        for f in self.subs.lock().iter() {
            f();
        }
    }

    pub fn current_person_id(&self) -> Option<String> {
        self.current_person_id.lock().clone()
    }

    /// 当前选用人员的性别（用于节点广播与后续生理期能力）。
    pub fn current_person_gender(&self) -> crate::person::Gender {
        self.current_person_id()
            .and_then(|id| self.person_store.get(&id))
            .map(|p| p.gender)
            .unwrap_or_default()
    }

    /// 设置当前会话人员性别（男/女）；会先确保已有会话人员档。
    pub fn set_current_person_gender(&self, gender: Gender) -> anyhow::Result<()> {
        if matches!(gender, Gender::Unknown) {
            anyhow::bail!("请选择性别");
        }
        self.ensure_session_person()?;
        let id = self
            .current_person_id()
            .ok_or_else(|| anyhow::anyhow!("请先完成身份解锁"))?;
        let name = self.person_name(&id);
        let disabled = self
            .person_store
            .get(&id)
            .map(|p| p.disabled)
            .unwrap_or(false);
        self.update_person(&id, &name, gender, disabled)
    }

    pub fn current_person_birth(&self) -> (String, Option<u8>) {
        self.current_person_id()
            .and_then(|id| self.person_store.get(&id))
            .map(|p| (p.birth_ymd, p.birth_hour))
            .unwrap_or_default()
    }

    /// 设置当前身份可选生辰；`birth_ymd` 空表示清除；时辰 `None` 为未知。
    pub fn set_current_person_birth(
        &self,
        birth_ymd: &str,
        birth_hour: Option<u8>,
    ) -> anyhow::Result<()> {
        if let Some(h) = birth_hour {
            if h > 23 {
                anyhow::bail!("时辰无效");
            }
        }
        let ymd = birth_ymd.trim();
        if !ymd.is_empty()
            && chrono::NaiveDate::parse_from_str(ymd, "%Y-%m-%d").is_err()
        {
            anyhow::bail!("生日格式应为 YYYY-MM-DD");
        }
        self.ensure_session_person()?;
        let id = self
            .current_person_id()
            .ok_or_else(|| anyhow::anyhow!("请先完成身份解锁"))?;
        let (aid, aname) = self.current_actor();
        self.person_store
            .set_birth(&id, ymd, birth_hour, &aid, &aname)?;
        self.fire();
        Ok(())
    }

    pub fn set_current_person(&self, id: Option<String>) {
        *self.current_person_id.lock() = id;
    }

    fn current_actor(&self) -> (String, String) {
        (self.session_fp.clone(), self.session_alias.clone())
    }

    pub fn add(
        &self,
        title: &str,
        content: &str,
        space: MemoSpace,
        lan_share: LanShare,
    ) -> anyhow::Result<String> {
        self.add_full(
            title,
            content,
            space,
            lan_share,
            MemoLifecycle::Permanent,
            MemoCategory::Todo,
            "",
            "",
            &[],
            MemoPriority::Normal,
            0,
        )
    }

    pub fn add_full(
        &self,
        title: &str,
        content: &str,
        space: MemoSpace,
        lan_share: LanShare,
        lifecycle: MemoLifecycle,
        category: MemoCategory,
        due_date: &str,
        end_date: &str,
        tags: &[String],
        priority: MemoPriority,
        remind_before_days: u32,
    ) -> anyhow::Result<String> {
        let id = Uuid::new_v4().to_string().replace('-', "");
        self.add_full_with_id(
            &id,
            title,
            content,
            space,
            lan_share,
            lifecycle,
            category,
            due_date,
            end_date,
            tags,
            priority,
            remind_before_days,
        )
    }

    /// 使用预定 id 创建（便于新建表单先插图再保存）。
    pub fn add_full_with_id(
        &self,
        id: &str,
        title: &str,
        content: &str,
        space: MemoSpace,
        lan_share: LanShare,
        lifecycle: MemoLifecycle,
        category: MemoCategory,
        due_date: &str,
        end_date: &str,
        tags: &[String],
        priority: MemoPriority,
        remind_before_days: u32,
    ) -> anyhow::Result<String> {
        let (due_date, end_date) = dates_for_save(category, due_date, end_date);
        let _ = lifecycle;
        let lifecycle = MemoLifecycle::Permanent;
        let ct = crypto::encrypt_string(&self.key, content)?;
        let id = id.trim();
        let id = if id.is_empty() {
            Uuid::new_v4().to_string().replace('-', "")
        } else {
            id.to_string()
        };
        let (aid, aname) = self.current_actor();
        let item = self.store.put(
            &id,
            title,
            &ct,
            &aid,
            &aname,
            space,
            lan_share,
            &self.session_fp,
            lifecycle,
            category,
            &due_date,
            &end_date,
            false,
            tags,
            priority,
            remind_before_days,
            "",
        )?;
        if item.lan_share == LanShare::Off {
            self.push_private_backup(&item)?;
        }
        self.fire();
        Ok(id)
    }

    pub fn list(&self) -> Vec<MemoView> {
        self.store
            .get_visible()
            .into_iter()
            .filter(|it| {
                it.lan_share == LanShare::On
                    || it.visibility == MemoVisibility::Public
                    || it.owner_fp.is_empty()
                    || it.owner_fp == self.session_fp
            })
            .map(|it| self.to_view_meta(it))
            .collect()
    }

    pub fn list_trash(&self) -> Vec<MemoView> {
        self.store
            .get_deleted()
            .into_iter()
            .filter(|it| {
                it.lan_share == LanShare::On
                    || it.visibility == MemoVisibility::Public
                    || it.owner_fp.is_empty()
                    || it.owner_fp == self.session_fp
            })
            .map(|it| self.to_view_meta(it))
            .collect()
    }

    /// 列表用：迁移元数据，不解正文。
    fn to_view_meta(&self, mut it: MemoItem) -> MemoView {
        migrate_legacy_item(&mut it);
        MemoView {
            id: it.id,
            title: it.title,
            content: String::new(),
            content_loaded: false,
            deleted: it.deleted,
            version: it.version,
            node_id: it.node_id,
            visibility: it.visibility,
            space: it.space,
            lan_share: it.lan_share,
            owner_fp: it.owner_fp,
            modified_at: it.modified_at,
            lifecycle: it.lifecycle.normalize(),
            deleted_at: it.deleted_at,
            category: it.category,
            due_date: it.due_date,
            end_date: it.end_date,
            remind_before_days: it.remind_before_days,
            remind_seen_for: it.remind_seen_for,
            done: it.done,
            tags: it.tags,
            priority: it.priority,
        }
    }

    /// 按需解密单条正文。
    pub fn load_content(&self, id: &str) -> anyhow::Result<String> {
        let it = self
            .store
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("备忘不存在"))?;
        if it.visibility == MemoVisibility::Private
            && it.lan_share == LanShare::Off
            && !it.owner_fp.is_empty()
            && it.owner_fp != self.session_fp
        {
            anyhow::bail!("无权读取他人私密备忘");
        }
        crypto::decrypt_string(&self.key, &it.content).or_else(|_| {
            if it.visibility == MemoVisibility::Public || it.lan_share == LanShare::On {
                Ok(it.content.clone())
            } else {
                Err(anyhow::anyhow!("解密失败"))
            }
        })
    }

    /// 元数据 + 正文（编辑/导出等）。
    pub fn get_view(&self, id: &str) -> anyhow::Result<MemoView> {
        let it = self
            .store
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("备忘不存在"))?;
        let mut v = self.to_view_meta(it);
        v.content = self.load_content(id)?;
        v.content_loaded = true;
        Ok(v)
    }

    pub fn edit(&self, id: &str, title: &str, content: &str) -> anyhow::Result<()> {
        let prev = self
            .store
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("备忘不存在"))?;
        self.edit_full(
            id,
            title,
            content,
            prev.space,
            prev.lan_share,
            MemoLifecycle::Permanent,
            prev.category,
            &prev.due_date,
            &prev.end_date,
            prev.done,
            &prev.tags,
            prev.priority,
            prev.remind_before_days,
            &prev.remind_seen_for,
        )
    }

    pub fn edit_full(
        &self,
        id: &str,
        title: &str,
        content: &str,
        space: MemoSpace,
        lan_share: LanShare,
        lifecycle: MemoLifecycle,
        category: MemoCategory,
        due_date: &str,
        end_date: &str,
        done: bool,
        tags: &[String],
        priority: MemoPriority,
        remind_before_days: u32,
        remind_seen_for: &str,
    ) -> anyhow::Result<()> {
        let prev = self
            .store
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("备忘不存在"))?;
        if prev.visibility == MemoVisibility::Private
            && prev.lan_share == LanShare::Off
            && prev.owner_fp != self.session_fp
        {
            anyhow::bail!("无权编辑他人私密备忘");
        }
        let (due_date, end_date) = dates_for_save(category, due_date, end_date);
        let _ = lifecycle;
        let lifecycle = MemoLifecycle::Permanent;
        let (_, _, lan_norm, visibility, _) =
            normalize_memo_fields(category, space, lan_share, &due_date, tags);
        let owner_fp = if visibility == MemoVisibility::Private || lan_norm == LanShare::Off {
            if prev.owner_fp.is_empty() {
                self.session_fp.as_str()
            } else {
                prev.owner_fp.as_str()
            }
        } else {
            prev.owner_fp.as_str()
        };
        let ct = crypto::encrypt_string(&self.key, content)?;
        let (aid, aname) = self.current_actor();
        let item = self.store.put(
            id,
            title,
            &ct,
            &aid,
            &aname,
            space,
            lan_share,
            owner_fp,
            lifecycle,
            category,
            &due_date,
            &end_date,
            done,
            tags,
            priority,
            remind_before_days,
            remind_seen_for,
        )?;
        if item.lan_share == LanShare::Off {
            self.push_private_backup(&item)?;
        }
        self.fire();
        Ok(())
    }

    /// 标记某条备忘的到期提醒已弹出（防重复）。
    pub fn ack_remind(&self, id: &str) -> anyhow::Result<()> {
        let prev = self
            .store
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("备忘不存在"))?;
        if prev.due_date.trim().is_empty() {
            return Ok(());
        }
        if prev.remind_seen_for == prev.due_date {
            return Ok(());
        }
        let plain = self.load_content(id).unwrap_or_default();
        self.edit_full(
            id,
            &prev.title,
            &plain,
            prev.space,
            prev.lan_share,
            MemoLifecycle::Permanent,
            prev.category,
            &prev.due_date,
            &prev.end_date,
            prev.done,
            &prev.tags,
            prev.priority,
            prev.remind_before_days,
            &prev.due_date,
        )
    }

    pub fn set_done(&self, id: &str, done: bool) -> anyhow::Result<()> {
        let prev = self
            .store
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("备忘不存在"))?;
        let plain = self.load_content(id).unwrap_or_default();
        self.edit_full(
            id,
            &prev.title,
            &plain,
            prev.space,
            prev.lan_share,
            MemoLifecycle::Permanent,
            prev.category,
            &prev.due_date,
            &prev.end_date,
            done,
            &prev.tags,
            prev.priority,
            prev.remind_before_days,
            &prev.remind_seen_for,
        )
    }

    pub fn upsert_imported(&self, view: &MemoView) -> anyhow::Result<()> {
        let owner = if view.owner_fp.is_empty() {
            self.session_fp.as_str()
        } else {
            view.owner_fp.as_str()
        };
        let ct = crypto::encrypt_string(&self.key, &view.content)?;
        let (aid, aname) = self.current_actor();
        let item = self.store.put(
            &view.id,
            &view.title,
            &ct,
            &aid,
            &aname,
            view.space,
            view.lan_share,
            owner,
            MemoLifecycle::Permanent,
            view.category,
            &view.due_date,
            &view.end_date,
            view.done,
            &view.tags,
            view.priority,
            view.remind_before_days,
            &view.remind_seen_for,
        )?;
        if item.lan_share == LanShare::Off {
            self.push_private_backup(&item)?;
        }
        self.fire();
        Ok(())
    }

    fn push_private_backup(&self, item: &MemoItem) -> anyhow::Result<()> {
        if !self.cfg.backup_enabled || item.lan_share != LanShare::Off {
            return Ok(());
        }
        // 已彻底清除（无正文）不推托管密文
        if item.deleted && item.content.is_empty() {
            return Ok(());
        }
        let plain = crypto::decrypt_string(&self.key, &item.content)?;
        let data_dir = Path::new(&self.cfg.data_dir);
        let atts =
            crate::attachments::pack_for_content(data_dir, &item.id, &plain).unwrap_or_default();
        let ciphertext = crate::hosted::HostedMemoPayload::encode_ciphertext(
            &self.key,
            item,
            &plain,
            atts,
        )?;
        let blob = HostedBlob {
            owner_fp: item.owner_fp.clone(),
            memo_id: item.id.clone(),
            version: item.version,
            ciphertext,
            title_hint: item.title.clone(),
            visibility: "private".into(),
            content_modified_at: item.modified_at.clone(),
            backed_up_at: String::new(),
            updated_at: chrono::Local::now().to_rfc3339(),
            source_node: self.cfg.node_id.clone(),
            lifecycle: MemoLifecycle::Permanent,
            deleted: item.deleted,
            deleted_at: item.deleted_at.clone(),
        };
        // 本机也留一份索引，便于无网络时对照
        let _ = self.hosted.upsert_blob(blob.clone());
        if let Some(bc) = self.store.broadcaster_opt() {
            bc.broadcast_hosted(&blob);
        }
        Ok(())
    }

    pub fn restore_from_hosted(&self) -> anyhow::Result<usize> {
        let blobs = self.hosted.blobs_for_owner(&self.session_fp);
        let mut n = 0usize;
        for blob in blobs {
            let restored = match crate::hosted::HostedMemoPayload::decode_for_restore(
                &self.key,
                &blob.ciphertext,
                &blob.title_hint,
            ) {
                Ok(v) => v,
                Err(_) => continue,
            };
            let _ = crate::attachments::restore_packed(
                Path::new(&self.cfg.data_dir),
                &blob.memo_id,
                &restored.attachments,
            );
            let existing = self.store.get(&blob.memo_id);
            if let Some(ex) = &existing {
                if ex.version > blob.version {
                    continue;
                }
                if ex.version == blob.version {
                    // 同版本：允许用主机 tombstone 对齐删除态，或修正占位标题
                    let align_deleted = blob.deleted && !ex.deleted;
                    let can_fix_title = !blob.deleted
                        && crate::hosted::is_restore_placeholder(&ex.title)
                        && !crate::hosted::is_restore_placeholder(&restored.title)
                        && ex.title != restored.title;
                    if !align_deleted && !can_fix_title {
                        continue;
                    }
                }
            }
            // v3：用载荷导航元数据；v1/v2：尽量保留本地已有非占位条目的元数据
            let nav = if let Some(nav) = restored.nav {
                nav
            } else if let Some(ex) = existing.as_ref().filter(|ex| {
                !crate::hosted::is_restore_placeholder(&ex.title) || !ex.due_date.is_empty()
            }) {
                crate::hosted::HostedNavMeta::from_existing(ex)
            } else {
                crate::hosted::HostedNavMeta::default()
            };
            let (aid, aname) = self.current_actor();
            let (category, space, lan_share, visibility, tags) = normalize_memo_fields(
                nav.category,
                nav.space,
                nav.lan_share,
                &nav.due_date,
                &nav.tags,
            );
            let item = MemoItem {
                id: blob.memo_id.clone(),
                title: restored.title,
                content: restored.content_ct,
                deleted: blob.deleted,
                version: blob.version.max(1),
                node_id: self.cfg.node_id.clone(),
                modified_by_person_id: aid,
                modified_by_name: aname,
                visibility,
                space,
                lan_share,
                owner_fp: self.session_fp.clone(),
                modified_at: if blob.content_modified_at.is_empty() {
                    blob.updated_at.clone()
                } else {
                    blob.content_modified_at.clone()
                },
                lifecycle: MemoLifecycle::Permanent,
                deleted_at: if blob.deleted {
                    if blob.deleted_at.is_empty() {
                        chrono::Local::now().to_rfc3339()
                    } else {
                        blob.deleted_at.clone()
                    }
                } else {
                    String::new()
                },
                category,
                due_date: nav.due_date,
                end_date: nav.end_date,
                remind_before_days: nav.remind_before_days,
                remind_seen_for: nav.remind_seen_for,
                done: nav.done,
                tags,
                priority: nav.priority,
            };
            self.store.force_put_restored(item)?;
            n += 1;
        }
        if n > 0 {
            self.fire();
        }
        Ok(n)
    }

    pub fn ingest_hosted_blob(&self, blob: HostedBlob) -> anyhow::Result<bool> {
        if !self.cfg.accept_foreign_backup && blob.owner_fp != self.session_fp {
            return Ok(false);
        }
        self.hosted.upsert_blob(blob)
    }

    /// 将本机私有备忘重新打成托管备份并广播（含回收站 tombstone）。
    pub fn republish_private_backups(&self) -> anyhow::Result<usize> {
        if !self.cfg.backup_enabled {
            return Ok(0);
        }
        let mut n = 0usize;
        let mut items = self.store.get_visible();
        items.extend(self.store.get_deleted());
        for item in items {
            if item.lan_share != LanShare::Off && item.visibility != MemoVisibility::Private {
                continue;
            }
            if item.lan_share == LanShare::On {
                continue;
            }
            if !item.owner_fp.is_empty() && item.owner_fp != self.session_fp {
                continue;
            }
            if crate::hosted::is_restore_placeholder(&item.title) {
                continue;
            }
            if item.content.is_empty() {
                continue;
            }
            self.push_private_backup(&item)?;
            n += 1;
        }
        Ok(n)
    }

    pub fn remove_hosted_blob(&self, owner_fp: &str, memo_id: &str) -> anyhow::Result<bool> {
        self.hosted.remove_blob(owner_fp, memo_id)
    }

    pub fn hosted_meta_for(&self, owner_fp: &str) -> Vec<crate::hosted::BackupMetaItem> {
        self.hosted.meta_for_owner(owner_fp)
    }

    pub fn hosted_blobs_for_ids(
        &self,
        owner_fp: &str,
        memo_ids: &[String],
    ) -> Vec<HostedBlob> {
        self.hosted.blobs_for_ids(owner_fp, memo_ids)
    }

    pub fn purge_hosted_for_space(&self, need: u64) -> anyhow::Result<usize> {
        self.hosted.purge_for_space(need)
    }

    pub fn verify_password(&self, _password: &str) -> anyhow::Result<()> {
        Ok(())
    }

    /// 软删：移入回收站；私有则推 tombstone（仍保留主机密文）
    pub fn delete(&self, id: &str) -> anyhow::Result<()> {
        let prev = self
            .store
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("备忘不存在"))?;
        if prev.visibility == MemoVisibility::Private && prev.owner_fp != self.session_fp {
            anyhow::bail!("无权删除他人私密备忘");
        }
        let (aid, aname) = self.current_actor();
        let item = self.store.delete(id, &aid, &aname)?;
        if item.visibility == MemoVisibility::Private {
            let _ = self.push_private_backup(&item);
        }
        self.fire();
        Ok(())
    }

    /// 从回收站恢复
    pub fn undelete(&self, id: &str) -> anyhow::Result<()> {
        let prev = self
            .store
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("备忘不存在"))?;
        if prev.visibility == MemoVisibility::Private && prev.owner_fp != self.session_fp {
            anyhow::bail!("无权恢复他人私密备忘");
        }
        if prev.content.is_empty() {
            anyhow::bail!("已彻底清除，无法恢复");
        }
        let (aid, aname) = self.current_actor();
        let item = self.store.undelete(id, &aid, &aname)?;
        if item.visibility == MemoVisibility::Private {
            let _ = self.push_private_backup(&item);
        }
        self.fire();
        Ok(())
    }

    /// 彻底清除：清空正文并从主机抹除备份
    pub fn purge_deleted(&self, id: &str) -> anyhow::Result<()> {
        let prev = self
            .store
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("备忘不存在"))?;
        if prev.visibility == MemoVisibility::Private && prev.owner_fp != self.session_fp {
            anyhow::bail!("无权清除他人私密备忘");
        }
        let (aid, aname) = self.current_actor();
        let item = self.store.purge(id, &aid, &aname)?;
        crate::attachments::delete_memo_dir(Path::new(&self.cfg.data_dir), id);
        if item.visibility == MemoVisibility::Private {
            let owner = if item.owner_fp.is_empty() {
                self.session_fp.as_str()
            } else {
                item.owner_fp.as_str()
            };
            let _ = self.hosted.remove_blob(owner, &item.id);
            if let Some(bc) = self.store.broadcaster_opt() {
                bc.broadcast_hosted_purge(owner, &item.id, item.version);
            }
        }
        self.fire();
        Ok(())
    }

    /// 一键清空回收站：彻底清除当前可见的全部已删条目。
    pub fn empty_trash(&self) -> anyhow::Result<usize> {
        let ids: Vec<_> = self.list_trash().into_iter().map(|m| m.id).collect();
        let mut n = 0usize;
        for id in ids {
            self.purge_deleted(&id)?;
            n += 1;
        }
        Ok(n)
    }

    /// 扫描超期回收站项并彻底清除
    pub fn purge_expired_trash(&self) -> anyhow::Result<usize> {
        let retention = chrono::Duration::try_days(TRASH_RETENTION_DAYS).unwrap_or_default();
        let cutoff = chrono::Local::now() - retention;
        let mut n = 0usize;
        for it in self.store.get_deleted() {
            if it.visibility == MemoVisibility::Private && it.owner_fp != self.session_fp {
                continue;
            }
            let Some(at) = chrono::DateTime::parse_from_rfc3339(&it.deleted_at).ok() else {
                continue;
            };
            if at < cutoff {
                self.purge_deleted(&it.id)?;
                n += 1;
            }
        }
        Ok(n)
    }

    pub fn verify_audit(&self) -> (bool, String) {
        match self.audit.verify_file() {
            Ok(()) => (true, String::new()),
            Err(e) => (false, e),
        }
    }

    /// 支持反馈工单创建写入审计链（entity=feedback）。
    pub fn record_feedback_create(
        &self,
        ticket_id: &str,
        subject: &str,
        body: &str,
        status: &str,
    ) -> anyhow::Result<()> {
        let preview: String = body.chars().take(200).collect();
        let body_sha256 = {
            use sha2::{Digest, Sha256};
            hex::encode(Sha256::digest(body.as_bytes()))
        };
        let (aid, aname) = self.current_actor();
        let after = serde_json::json!({
            "ticket_id": ticket_id,
            "subject": subject,
            "status": status,
            "body_preview": preview,
            "body_sha256": body_sha256,
        });
        let data = EventData {
            event_type: EventType::Create,
            entity: "feedback".into(),
            memo_id: ticket_id.to_string(),
            before: None,
            after: Some(after),
            node_id: self.cfg.node_id.clone(),
            source: "support".into(),
            actor_person_id: Some(aid),
            actor_name: Some(aname),
        };
        self.audit.append_value(serde_json::to_value(data)?)
    }

    /// 工单状态变更写入审计链。
    pub fn record_feedback_status_change(
        &self,
        ticket_id: &str,
        subject: &str,
        before_status: &str,
        after_status: &str,
        reply_summary: &str,
    ) -> anyhow::Result<()> {
        let (aid, aname) = self.current_actor();
        let before = serde_json::json!({
            "ticket_id": ticket_id,
            "subject": subject,
            "status": before_status,
        });
        let after = serde_json::json!({
            "ticket_id": ticket_id,
            "subject": subject,
            "status": after_status,
            "reply_summary": reply_summary,
        });
        let data = EventData {
            event_type: EventType::Modify,
            entity: "feedback".into(),
            memo_id: ticket_id.to_string(),
            before: Some(before),
            after: Some(after),
            node_id: self.cfg.node_id.clone(),
            source: "support".into(),
            actor_person_id: Some(aid),
            actor_name: Some(aname),
        };
        self.audit.append_value(serde_json::to_value(data)?)
    }

    pub fn export_txt(&self, path: PathBuf, ids: Option<Vec<String>>) -> anyhow::Result<()> {
        let all = self.list();
        let items: Vec<_> = match ids {
            None => all,
            Some(ids) => {
                let set: std::collections::HashSet<_> = ids.into_iter().collect();
                all.into_iter().filter(|i| set.contains(&i.id)).collect()
            }
        };
        export_txt(&path, &self.cfg.node_id, &items)
    }

    pub fn export_backup(&self, path: &Path, password: &str) -> anyhow::Result<()> {
        backup::export_encrypted(
            path,
            &self.cfg,
            password,
            &self.list(),
            &self.list_persons(),
        )
    }

    pub fn import_backup(&self, path: &Path, password: &str) -> anyhow::Result<usize> {
        let bundle = backup::import_encrypted(path, password)?;
        let mut n = 0usize;
        let data_dir = Path::new(&self.cfg.data_dir);
        for (i, it) in bundle.memos.iter().enumerate() {
            self.upsert_imported(it)?;
            if let Some(atts) = bundle.memo_attachments.get(i) {
                let _ = crate::attachments::restore_packed(data_dir, &it.id, atts);
            }
            n += 1;
        }
        for p in &bundle.persons {
            let placeholder = format!("reset-{}", &p.id[..8.min(p.id.len())]);
            let (aid, aname) = self.current_actor();
            let _ = self.person_store.put_local(
                &p.id,
                &p.name,
                Some(&placeholder),
                p.disabled,
                p.gender,
                None,
                &aid,
                &aname,
            );
            n += 1;
        }
        self.fire();
        Ok(n)
    }

    pub fn take_conflicts(&self) -> Vec<ConflictNotice> {
        let mut out = self.store.take_conflicts();
        out.extend(self.person_store.take_conflicts());
        out
    }

    pub fn history_for(&self, entity: &str, id: &str) -> anyhow::Result<Vec<HistoryEvent>> {
        let entries = self.audit.read_all()?;
        let mut out = Vec::new();
        for e in entries {
            let ed: EventData = match serde_json::from_value(e.data.clone()) {
                Ok(v) => v,
                Err(_) => continue,
            };
            if ed.entity != entity || ed.memo_id != id {
                continue;
            }
            let et = match ed.event_type {
                EventType::Create => "CREATE",
                EventType::Modify => "MODIFY",
                EventType::Delete => "DELETE",
            };
            let before = ed
                .before
                .as_ref()
                .and_then(|v| self.snapshot_for_entity(entity, v).ok());
            let after = ed
                .after
                .as_ref()
                .and_then(|v| self.snapshot_for_entity(entity, v).ok());
            let author_node = after
                .as_ref()
                .map(|s| s.node_id.clone())
                .unwrap_or_else(|| ed.node_id.clone());
            let actor_person_id = ed.actor_person_id.unwrap_or_default();
            let actor_name = ed.actor_name.unwrap_or_default();
            out.push(HistoryEvent {
                seq: e.seq,
                time: e.time,
                event_type: et.into(),
                actor_person_id,
                actor_name,
                author_node,
                record_node: ed.node_id,
                source: ed.source,
                before,
                after,
            });
        }
        Ok(out)
    }

    fn snapshot_for_entity(
        &self,
        entity: &str,
        v: &serde_json::Value,
    ) -> anyhow::Result<HistorySnapshot> {
        match entity {
            "memo" => self.snapshot_from_memo(v),
            "person" => self.snapshot_from_person(v),
            _ => anyhow::bail!("未知实体类型: {entity}"),
        }
    }

    fn snapshot_from_memo(&self, v: &serde_json::Value) -> anyhow::Result<HistorySnapshot> {
        let item: MemoItem = serde_json::from_value(v.clone())?;
        let content = if item.content.is_empty() {
            String::new()
        } else {
            crypto::decrypt_string(&self.key, &item.content)
                .unwrap_or_else(|_| "[无法解密]".into())
        };
        Ok(HistorySnapshot {
            title: item.title,
            content,
            version: item.version,
            node_id: item.node_id,
            deleted: item.deleted,
        })
    }

    fn snapshot_from_person(&self, v: &serde_json::Value) -> anyhow::Result<HistorySnapshot> {
        let item: Person = serde_json::from_value(v.clone())?;
        let content = format!(
            "禁用: {}\n已删除: {}",
            if item.disabled { "是" } else { "否" },
            if item.deleted { "是" } else { "否" }
        );
        Ok(HistorySnapshot {
            title: item.name,
            content,
            version: item.version,
            node_id: item.node_id,
            deleted: item.deleted,
        })
    }

    pub fn notify_updated(&self) {
        self.fire();
    }

    pub fn display_name_for(&self, node_id: &str) -> String {
        if node_id == self.cfg.node_id {
            let dn = self.cfg.node_display_name.trim();
            if !dn.is_empty() {
                return format!("{dn} ({node_id})");
            }
        }
        node_id.to_string()
    }

    pub fn disk_space(&self) -> crate::disk::DiskSpace {
        crate::disk::probe_data_dir(Path::new(&self.cfg.data_dir))
    }

    pub fn list_persons(&self) -> Vec<PersonView> {
        let mut v: Vec<_> = self
            .person_store
            .get_visible()
            .iter()
            .map(PersonStore::to_view)
            .collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }

    pub fn list_active_persons(&self) -> Vec<PersonView> {
        self.list_persons()
            .into_iter()
            .filter(|p| !p.disabled)
            .collect()
    }

    pub fn add_person(&self, name: &str, _password: &str) -> anyhow::Result<String> {
        self.add_person_with_gender(name, Gender::Unknown)
    }

    pub fn add_person_with_gender(&self, name: &str, gender: Gender) -> anyhow::Result<String> {
        let name = name.trim();
        if name.is_empty() {
            anyhow::bail!("姓名不能为空");
        }
        if matches!(gender, Gender::Unknown) {
            anyhow::bail!("请选择性别");
        }
        let id = Uuid::new_v4().to_string().replace('-', "");
        let (aid, aname) = self.current_actor();
        self.person_store
            .put_local(&id, name, None, false, gender, None, &aid, &aname)?;
        self.fire();
        Ok(id)
    }

    pub fn update_person(
        &self,
        id: &str,
        name: &str,
        gender: Gender,
        disabled: bool,
    ) -> anyhow::Result<()> {
        let name = name.trim();
        if name.is_empty() {
            anyhow::bail!("姓名不能为空");
        }
        if matches!(gender, Gender::Unknown) {
            anyhow::bail!("请选择性别");
        }
        let prev = self
            .person_store
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("人员不存在"))?;
        let (aid, aname) = self.current_actor();
        self.person_store.put_local(
            id,
            name,
            None,
            disabled,
            gender,
            Some((prev.salt_hex, prev.password_verifier)),
            &aid,
            &aname,
        )?;
        self.fire();
        Ok(())
    }

    pub fn disable_person(&self, id: &str, disabled: bool) -> anyhow::Result<()> {
        let prev = self
            .person_store
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("人员不存在"))?;
        let (aid, aname) = self.current_actor();
        self.person_store.put_local(
            id,
            &prev.name,
            None,
            disabled,
            prev.gender,
            Some((prev.salt_hex, prev.password_verifier)),
            &aid,
            &aname,
        )?;
        self.fire();
        Ok(())
    }

    pub fn delete_person(&self, id: &str, _master_password: &str) -> anyhow::Result<()> {
        let (aid, aname) = self.current_actor();
        self.person_store.delete(id, &aid, &aname)?;
        if self.current_person_id() == Some(id.to_string()) {
            self.set_current_person(None);
        }
        self.fire();
        Ok(())
    }

    pub fn select_person(&self, id: &str) -> anyhow::Result<()> {
        let p = self
            .person_store
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("人员不存在"))?;
        if p.deleted || p.disabled {
            anyhow::bail!("该人员已禁用");
        }
        self.set_current_person(Some(id.to_string()));
        Ok(())
    }

    /// 解锁后对齐会话身份与人员目录：匹配姓名 / 唯一活跃人 / 自动建档。
    pub fn ensure_session_person(&self) -> anyhow::Result<()> {
        if let Some(id) = self.current_person_id() {
            if let Some(p) = self.person_store.get(&id) {
                if !p.deleted && !p.disabled {
                    return Ok(());
                }
            }
            self.set_current_person(None);
        }

        let active = self.list_active_persons();
        let alias = self.session_alias.trim();
        let alias_name = if alias.is_empty() {
            crate::identity_keys::IdentityKeys::short_fp(&self.session_fp)
        } else {
            alias.to_string()
        };

        if let Some(p) = active.iter().find(|p| p.name.trim() == alias_name) {
            return self.select_person(&p.id);
        }
        if active.len() == 1 {
            return self.select_person(&active[0].id);
        }
        if active.is_empty() {
            let id = Uuid::new_v4().to_string().replace('-', "");
            let (aid, aname) = self.current_actor();
            self.person_store.put_local(
                &id,
                &alias_name,
                None,
                false,
                Gender::Unknown,
                None,
                &aid,
                &aname,
            )?;
            self.set_current_person(Some(id));
            self.fire();
            return Ok(());
        }
        // 多名且无姓名匹配：留给用户在人员目录「设为当前」
        Ok(())
    }

    pub fn verify_person_password(&self, id: &str, _password: &str) -> anyhow::Result<()> {
        self.select_person(id)
    }

    pub fn person_name(&self, id: &str) -> String {
        self.person_store
            .get(id)
            .map(|p| p.name)
            .unwrap_or_else(|| id.to_string())
    }

    pub fn merge_person(&self, remote: Person, source: &str) -> anyhow::Result<bool> {
        let ok = self.person_store.merge(remote, source)?;
        if ok {
            self.fire();
        }
        Ok(ok)
    }

    pub fn get_cycle(&self, person_id: &str) -> Option<CycleConfig> {
        self.cycle_store.get(person_id)
    }

    pub fn set_cycle(&self, person_id: &str, cfg: CycleConfig) -> anyhow::Result<()> {
        if self.person_store.get(person_id).is_none() {
            anyhow::bail!("人员不存在");
        }
        self.cycle_store.set(person_id, cfg)?;
        self.fire();
        Ok(())
    }

    pub fn current_cycle(&self) -> Option<CycleConfig> {
        let id = self.current_person_id()?;
        self.cycle_store.get(&id)
    }

    pub fn is_period_day(&self, ymd: &str) -> bool {
        self.current_cycle()
            .map(|c| c.is_predicted_period_day(ymd))
            .unwrap_or(false)
    }

    pub fn get_male_health(&self, person_id: &str) -> Option<MaleHealthConfig> {
        self.male_health_store.get(person_id)
    }

    pub fn set_male_health(&self, person_id: &str, cfg: MaleHealthConfig) -> anyhow::Result<()> {
        if self.person_store.get(person_id).is_none() {
            anyhow::bail!("人员不存在");
        }
        self.male_health_store.set(person_id, cfg)?;
        self.fire();
        Ok(())
    }

    pub fn current_male_health(&self) -> Option<MaleHealthConfig> {
        let id = self.current_person_id()?;
        self.male_health_store.get(&id)
    }

    /// 公开备忘同步用：活数据带明文；已删则发 tombstone（清空 content 减流量）。
    pub fn for_public_broadcast(&self, item: &MemoItem) -> Option<MemoItem> {
        if item.visibility != MemoVisibility::Public {
            return None;
        }
        let mut out = item.clone();
        if item.deleted {
            out.content.clear();
            return Some(out);
        }
        out.content = crypto::decrypt_string(&self.key, &item.content)
            .unwrap_or_else(|_| item.content.clone());
        Some(out)
    }

    /// 合并远端公开备忘（明文正文）到本机（再加密落盘）。
    pub fn merge_public_remote(&self, mut remote: MemoItem, source: &str) -> anyhow::Result<bool> {
        if remote.visibility != MemoVisibility::Public {
            // 忽略私人 mesh 更新
            return Ok(false);
        }
        if remote.deleted {
            // tombstone：保留空 content
            remote.content.clear();
        } else {
            let plain = remote.content.clone();
            remote.content = crypto::encrypt_string(&self.key, &plain)?;
        }
        let ok = self.store.merge(remote, source)?;
        if ok {
            self.fire();
        }
        Ok(ok)
    }
}


/// 用身份密钥对打开库；`local_password` 用于密封/校验本机私钥。
/// 身份元数据在节点根 `data_dir`；加密业务数据在 `vaults/{fingerprint}/`。
pub fn unlock_with_identity(
    cfg: Config,
    identity: &IdentityKeys,
    local_password: &str,
) -> anyhow::Result<(Arc<MemoService>, Arc<AuditLog>)> {
    crate::config::ensure_data_dir(&cfg)?;
    let data_dir = PathBuf::from(&cfg.data_dir);
    if identity_keys::looks_like_legacy_data(&data_dir) {
        // 兼容升级：把旧 keys/PEM + 根目录业务文件迁入 identities/vaults
        let migrated =
            identity_keys::migrate_legacy_data_dir(&data_dir, &cfg.node_display_name)?;
        if migrated.fingerprint != identity.fingerprint {
            anyhow::bail!(
                "旧版数据已升级为身份 {}，请选择该身份登录（当前选择不一致）",
                IdentityKeys::short_fp(&migrated.fingerprint)
            );
        }
    }
    identity_keys::write_schema_marker(&data_dir)?;
    identity.ensure_sealed(&data_dir, local_password)?;

    let vault = IdentityKeys::vault_dir(&data_dir, &identity.fingerprint);
    fs::create_dir_all(&vault)?;

    let key = identity.content_key();
    let keys = crate::audit::KeyPair::load_or_create(&vault)?;
    let audit_path = vault.join("audit.jsonl");
    let audit = Arc::new(AuditLog::open(audit_path, keys)?);
    let store = Arc::new(MemoStore::new(cfg.node_id.clone(), audit.clone()));
    store.rebuild_from_audit()?;

    let person_store = Arc::new(PersonStore::open(
        cfg.node_id.clone(),
        &vault,
        &key,
        cfg.argon2.clone(),
        audit.clone(),
    )?);
    let cycle_store = Arc::new(CycleStore::open(&vault, &key)?);
    let male_health_store = Arc::new(MaleHealthStore::open(&vault, &key)?);
    let hosted = Arc::new(HostedStore::open(&vault)?);

    let svc = MemoService::new(
        cfg,
        key,
        store,
        person_store,
        cycle_store,
        male_health_store,
        hosted,
        audit.clone(),
        identity.fingerprint.clone(),
        identity.alias.clone(),
    );
    Ok((svc, audit))
}


#[cfg(test)]
mod restore_tests {
    use super::*;
    use crate::hosted::HostedMemoPayload;
    use crate::store::MemoCategory;

    fn tmp_dir(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "memo-restore-{}-{}",
            tag,
            uuid::Uuid::new_v4()
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn open_svc(tag: &str) -> (Arc<MemoService>, PathBuf, IdentityKeys) {
        let dir = tmp_dir(tag);
        let id = IdentityKeys::generate("restore-test");
        id.seal_local_password(&dir, "pass1234").unwrap();
        let mut cfg = crate::config::default_config().unwrap();
        cfg.data_dir = dir.to_string_lossy().into_owned();
        cfg.backup_enabled = true;
        let (svc, _) = unlock_with_identity(cfg, &id, "pass1234").unwrap();
        (svc, dir, id)
    }

    /// 与 shell 页签归属一致：私密看 space；普通栏看 category。
    fn page_bucket(space: MemoSpace, category: MemoCategory, due_date: &str) -> &'static str {
        if space == MemoSpace::Private {
            "private"
        } else if category.bucket() == MemoCategory::Credentials
            || (category.legacy_tag().is_some() && due_date.trim().is_empty())
        {
            "memo"
        } else {
            "calendar"
        }
    }

    #[test]
    fn restore_v3_keeps_three_page_buckets() {
        let (svc, dir, _) = open_svc("v3");
        let key = svc.key.clone();
        let fp = svc.session_fp().to_string();

        // (id, title, cat, space, due, expect_page, expect_cat_after)
        let cases = [
            (
                "id-priv",
                "私密条",
                MemoCategory::GenderPrivate,
                MemoSpace::Private,
                "",
                "private",
                MemoCategory::Credentials,
            ),
            (
                "id-todo",
                "任务条",
                MemoCategory::Todo,
                MemoSpace::Normal,
                "2026-10-21 10:00",
                "calendar",
                MemoCategory::Todo,
            ),
            (
                "id-cred",
                "备忘条",
                MemoCategory::Credentials,
                MemoSpace::Normal,
                "",
                "memo",
                MemoCategory::Credentials,
            ),
        ];

        for (id, title, cat, space, due, expect, _) in cases {
            assert_eq!(page_bucket(space, cat, due), expect);
            let item = MemoItem {
                id: id.into(),
                title: title.into(),
                content: String::new(),
                deleted: false,
                version: 1,
                node_id: "n".into(),
                modified_by_person_id: String::new(),
                modified_by_name: String::new(),
                visibility: MemoVisibility::Private,
                space,
                lan_share: LanShare::Off,
                owner_fp: fp.clone(),
                modified_at: chrono::Local::now().to_rfc3339(),
                lifecycle: MemoLifecycle::Permanent,
                deleted_at: String::new(),
                category: cat,
                due_date: due.into(),
                end_date: String::new(),
                remind_before_days: 0,
                remind_seen_for: String::new(),
                done: false,
                tags: vec![],
                priority: MemoPriority::Normal,
            };
            let ciphertext =
                HostedMemoPayload::encode_ciphertext(&key, &item, "body", vec![]).unwrap();
            svc.hosted
                .upsert_blob(HostedBlob {
                    owner_fp: fp.clone(),
                    memo_id: id.into(),
                    version: 1,
                    ciphertext,
                    title_hint: title.into(),
                    visibility: "private".into(),
                    content_modified_at: item.modified_at.clone(),
                    backed_up_at: String::new(),
                    updated_at: chrono::Local::now().to_rfc3339(),
                    source_node: "n".into(),
                    lifecycle: MemoLifecycle::Permanent,
                    deleted: false,
                    deleted_at: String::new(),
                })
                .unwrap();
        }

        let n = svc.restore_from_hosted().unwrap();
        assert!(n >= 3);

        for (id, _, _, space, due, expect, expect_cat) in cases {
            let got = svc.store.get(id).expect("restored");
            assert_eq!(got.category, expect_cat);
            assert_eq!(got.space, space);
            assert_eq!(got.due_date, due);
            assert_eq!(page_bucket(got.space, got.category, &got.due_date), expect);
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_v2_preserves_local_category() {
        let (svc, dir, _) = open_svc("v2-keep");
        let id = svc
            .add_full(
                "本地私密",
                "正文",
                MemoSpace::Private,
                LanShare::Off,
                MemoLifecycle::Permanent,
                MemoCategory::Todo,
                "",
                "",
                &[],
                MemoPriority::Normal,
                0,
            )
            .unwrap();
        let local = svc.store.get(&id).unwrap();
        assert_eq!(local.category, MemoCategory::Todo);
        assert_eq!(local.space, MemoSpace::Private);

        // 用更高版本的 v2 blob 覆盖（无导航元数据）
        let v2_json = serde_json::json!({
            "format": "memo-hosted-v2",
            "title": "主机正文标题",
            "content": "主机新正文",
            "attachments": []
        });
        let ciphertext =
            crypto::encrypt_string(&svc.key, &v2_json.to_string()).unwrap();
        svc.hosted
            .upsert_blob(HostedBlob {
                owner_fp: svc.session_fp().to_string(),
                memo_id: id.clone(),
                version: local.version + 1,
                ciphertext,
                title_hint: "主机正文标题".into(),
                visibility: "private".into(),
                content_modified_at: chrono::Local::now().to_rfc3339(),
                backed_up_at: String::new(),
                updated_at: chrono::Local::now().to_rfc3339(),
                source_node: "remote".into(),
                lifecycle: MemoLifecycle::Permanent,
                deleted: false,
                deleted_at: String::new(),
            })
            .unwrap();

        let n = svc.restore_from_hosted().unwrap();
        assert_eq!(n, 1);
        let got = svc.store.get(&id).unwrap();
        // v2 无导航元数据：保留本地 Todo + 私密空间
        assert_eq!(got.category, MemoCategory::Todo);
        assert_eq!(got.space, MemoSpace::Private);
        assert_eq!(got.title, "主机正文标题");
        let plain = crypto::decrypt_string(&svc.key, &got.content).unwrap();
        assert_eq!(plain, "主机新正文");

        let _ = fs::remove_dir_all(&dir);
    }
}
