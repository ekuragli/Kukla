use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use super::MetadataDb;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseExpense {
    pub id: i64,
    pub folder_id: i64,
    pub entry_date: String,
    pub category: String,
    pub direction: String,
    pub amount_tl: f64,
    pub description: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseExpenseInput {
    pub folder_id: i64,
    pub entry_date: String,
    pub category: String,
    pub direction: String,
    pub amount_tl: f64,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseExpenseSummary {
    pub total_expense_tl: f64,
    pub total_income_tl: f64,
    pub balance_tl: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LegalSnippet {
    pub id: i64,
    pub title: String,
    pub category: String,
    pub tags: String,
    pub content: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LegalSnippetInput {
    pub id: Option<i64>,
    pub title: String,
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default)]
    pub tags: String,
    pub content: String,
}

fn default_category() -> String {
    "Genel".to_string()
}

pub(super) fn init_office_tables(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS case_expenses (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            folder_id INTEGER NOT NULL,
            entry_date TEXT NOT NULL,
            category TEXT NOT NULL CHECK (category IN ('harc','bilirkisi','tebligat','masraf','avans','tahsilat')),
            direction TEXT NOT NULL CHECK (direction IN ('gider','gelir')),
            amount_tl REAL NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (folder_id) REFERENCES case_folders(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS legal_snippets (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            category TEXT NOT NULL DEFAULT 'Genel',
            tags TEXT NOT NULL DEFAULT '',
            content TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE INDEX IF NOT EXISTS idx_case_expenses_folder ON case_expenses(folder_id, entry_date);
        ",
    )
    .context("Büro operasyon tabloları oluşturulamadı")?;
    Ok(())
}

const DEFAULT_SNIPPETS: &[(&str, &str, &str, &str)] = &[
    (
        "Zamanaşımı Def'i",
        "Savunma",
        "zamanaşımı, def'i, HMK",
        "Dava konusu alacak/talep yönünden kanunda öngörülen zamanaşımı süresi dava tarihinden önce dolmuş olduğundan, süresinde ileri sürülen zamanaşımı def'imiz doğrultusunda davanın öncelikle zamanaşımından reddine karar verilmesini talep ederiz.",
    ),
    (
        "Yetki İlk İtirazı",
        "Usul",
        "yetki, ilk itiraz, HMK 116",
        "HMK m. 6 vd. uyarınca genel yetkili mahkeme davalının yerleşim yeri mahkemesi olup, işbu dava yetkisiz mahkemede açılmıştır. Süresinde ileri sürdüğümüz yetki ilk itirazımızın kabulü ile dosyanın yetkili mahkemeye gönderilmesini arz ederiz.",
    ),
    (
        "İhtiyati Tedbir Talebi",
        "Talep",
        "ihtiyati tedbir, HMK 389",
        "Mevcut durumda meydana gelebilecek bir değişme nedeniyle hakkın elde edilmesinin önemli ölçüde zorlaşacağı veya tamamen imkânsız hâle geleceği anlaşıldığından, HMK m. 389 vd. uyarınca teminatsız/uygun teminat karşılığında ihtiyati tedbir kararı verilmesini talep ederiz.",
    ),
    (
        "İcra Takibine İtiraz Özeti",
        "İcra",
        "icra, itiraz, İİK 62",
        "Alacaklı tarafından başlatılan ilamsız icra takibine konu borç tarafımızca kabul edilmemekte olup; borcun tamamına, asıl alacağa, işlemiş faize, faiz oranına ve tüm fer'ilerine açıkça itiraz ediyoruz. Takibin durdurulmasına karar verilmesini arz ederiz.",
    ),
    (
        "Noter İhtarnamesi Kapanış",
        "İhtarname",
        "ihtarname, temerrüt, TBK 117",
        "İşbu ihtarnamenin tebliğinden itibaren [GÜN] gün içinde yukarıda belirtilen borcun ifa edilmemesi halinde, TBK m. 117 uyarınca temerrüt hükümlerinin doğacağını ve her türlü dava/icra hakkımızın yargılama giderleri ile vekalet ücreti tarafınıza ait olmak üzere kullanılacağını ihtaren bildiririz.",
    ),
];

impl MetadataDb {
    pub fn list_case_expenses(&self, folder_id: i64) -> Result<Vec<CaseExpense>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, folder_id, entry_date, category, direction, amount_tl, description, created_at
             FROM case_expenses WHERE folder_id = ?1 ORDER BY entry_date DESC, id DESC",
        )?;
        let rows = stmt.query_map(params![folder_id], |row| {
            Ok(CaseExpense {
                id: row.get(0)?,
                folder_id: row.get(1)?,
                entry_date: row.get(2)?,
                category: row.get(3)?,
                direction: row.get(4)?,
                amount_tl: row.get(5)?,
                description: row.get(6)?,
                created_at: row.get(7)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .context("Masraf kayıtları okunamadı")
    }

    pub fn add_case_expense(&self, input: &CaseExpenseInput) -> Result<i64> {
        if !input.amount_tl.is_finite() || input.amount_tl <= 0.0 {
            anyhow::bail!("Tutar pozitif olmalıdır.");
        }
        let category = match input.category.as_str() {
            "harc" | "bilirkisi" | "tebligat" | "masraf" | "avans" | "tahsilat" => {
                input.category.as_str()
            }
            _ => anyhow::bail!("Geçersiz masraf kategorisi."),
        };
        let direction = match input.direction.as_str() {
            "gider" | "gelir" => input.direction.as_str(),
            _ => anyhow::bail!("Geçersiz kayıt yönü (gider/gelir)."),
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO case_expenses (folder_id, entry_date, category, direction, amount_tl, description)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                input.folder_id,
                input.entry_date.trim(),
                category,
                direction,
                input.amount_tl,
                input.description.trim(),
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn delete_case_expense(&self, id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM case_expenses WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn case_expense_summary(&self, folder_id: i64) -> Result<CaseExpenseSummary> {
        let entries = self.list_case_expenses(folder_id)?;
        let mut total_expense = 0.0;
        let mut total_income = 0.0;
        for e in entries {
            if e.direction == "gelir" {
                total_income += e.amount_tl;
            } else {
                total_expense += e.amount_tl;
            }
        }
        let total_expense_tl = (total_expense * 100.0).round() / 100.0;
        let total_income_tl = (total_income * 100.0).round() / 100.0;
        Ok(CaseExpenseSummary {
            total_expense_tl,
            total_income_tl,
            balance_tl: ((total_income_tl - total_expense_tl) * 100.0).round() / 100.0,
        })
    }

    pub fn list_legal_snippets(&self) -> Result<Vec<LegalSnippet>> {
        let conn = self.conn.lock().unwrap();
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM legal_snippets", [], |r| r.get(0))?;
        if count == 0 {
            for (title, category, tags, content) in DEFAULT_SNIPPETS {
                conn.execute(
                    "INSERT INTO legal_snippets (title, category, tags, content) VALUES (?1, ?2, ?3, ?4)",
                    params![title, category, tags, content],
                )?;
            }
        }
        let mut stmt = conn.prepare(
            "SELECT id, title, category, tags, content, updated_at
             FROM legal_snippets ORDER BY updated_at DESC, id DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(LegalSnippet {
                id: row.get(0)?,
                title: row.get(1)?,
                category: row.get(2)?,
                tags: row.get(3)?,
                content: row.get(4)?,
                updated_at: row.get(5)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .context("Şablon kütüphanesi okunamadı")
    }

    pub fn save_legal_snippet(&self, input: &LegalSnippetInput) -> Result<i64> {
        let title = input.title.trim();
        let content = input.content.trim();
        if title.is_empty() || content.is_empty() {
            anyhow::bail!("Şablon başlığı ve metni zorunludur.");
        }
        let category = if input.category.trim().is_empty() {
            "Genel"
        } else {
            input.category.trim()
        };
        let conn = self.conn.lock().unwrap();
        if let Some(id) = input.id {
            conn.execute(
                "UPDATE legal_snippets
                 SET title = ?1, category = ?2, tags = ?3, content = ?4, updated_at = datetime('now')
                 WHERE id = ?5",
                params![title, category, input.tags.trim(), content, id],
            )?;
            return Ok(id);
        }
        conn.execute(
            "INSERT INTO legal_snippets (title, category, tags, content) VALUES (?1, ?2, ?3, ?4)",
            params![title, category, input.tags.trim(), content],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn delete_legal_snippet(&self, id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM legal_snippets WHERE id = ?1", params![id])?;
        Ok(())
    }
}
