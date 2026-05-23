use rusqlite::{Connection, Result, params};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Plataforma {
    pub id: i64,
    pub nombre: String,
    pub nombre_corto: String,
    pub fabricante: String,
    pub generacion: i64,
    pub tipo: String,
    pub anio_lanzamiento: i64,
    pub imagen_url: String,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Juego {
    pub id: i64,
    pub id_plataforma: i64,
    pub titulo: String,
    pub region: String,
    pub anio: i64,
    pub genero: String,
    pub desarrollador: String,
    pub publicador: String,
    pub descripcion: String,
    pub portada_url: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Rom {
    pub id: i64,
    pub id_juego: i64,
    pub nombre_archivo: String,
    pub tamano_bytes: i64,
    pub md5: String,
    pub tipo: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Fuente {
    pub id: i64,
    pub id_rom: i64,
    pub url: String,
    pub calidad: String,
    pub activo: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Imagen {
    pub id: i64,
    pub id_juego: i64,
    pub tipo: String,
    pub url: String,
    pub descripcion: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct JuegoConPlataforma {
    pub id: i64,
    pub titulo: String,
    pub region: String,
    pub anio: i64,
    pub genero: String,
    pub desarrollador: String,
    pub publicador: String,
    pub descripcion: String,
    pub portada_url: String,
    pub plataforma_nombre: String,
    pub plataforma_nombre_corto: String,
    pub id_plataforma: i64,
}

pub struct Database {
    pub conn: Mutex<Connection>,
}

impl Database {
    pub fn new(app_data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&app_data_dir).ok();
        let db_path = app_data_dir.join("catalog.db");

        let conn = Connection::open(&db_path)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;

        let db = Database {
            conn: Mutex::new(conn),
        };
        db.initialize_schema()?;
        db.seed_if_empty()?;
        Ok(db)
    }

    fn initialize_schema(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS plataformas (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                nombre TEXT NOT NULL,
                nombre_corto TEXT NOT NULL,
                fabricante TEXT NOT NULL,
                generacion INTEGER NOT NULL,
                tipo TEXT NOT NULL,
                anio_lanzamiento INTEGER NOT NULL,
                imagen_url TEXT NOT NULL DEFAULT ''
            );

            CREATE TABLE IF NOT EXISTS juegos (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                id_plataforma INTEGER NOT NULL,
                titulo TEXT NOT NULL,
                region TEXT NOT NULL DEFAULT 'NTSC-U',
                anio INTEGER NOT NULL DEFAULT 0,
                genero TEXT NOT NULL DEFAULT '',
                desarrollador TEXT NOT NULL DEFAULT '',
                publicador TEXT NOT NULL DEFAULT '',
                descripcion TEXT NOT NULL DEFAULT '',
                portada_url TEXT NOT NULL DEFAULT '',
                FOREIGN KEY (id_plataforma) REFERENCES plataformas(id)
            );

            CREATE TABLE IF NOT EXISTS roms (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                id_juego INTEGER NOT NULL,
                nombre_archivo TEXT NOT NULL,
                tamano_bytes INTEGER NOT NULL DEFAULT 0,
                md5 TEXT NOT NULL DEFAULT '',
                tipo TEXT NOT NULL DEFAULT 'rom',
                FOREIGN KEY (id_juego) REFERENCES juegos(id)
            );

            CREATE TABLE IF NOT EXISTS fuentes (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                id_rom INTEGER NOT NULL,
                url TEXT NOT NULL,
                calidad TEXT NOT NULL DEFAULT 'unknown',
                activo INTEGER NOT NULL DEFAULT 1,
                FOREIGN KEY (id_rom) REFERENCES roms(id)
            );

            CREATE TABLE IF NOT EXISTS imagenes (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                id_juego INTEGER NOT NULL,
                tipo TEXT NOT NULL DEFAULT 'cover',
                url TEXT NOT NULL,
                descripcion TEXT NOT NULL DEFAULT '',
                FOREIGN KEY (id_juego) REFERENCES juegos(id)
            );"
        )?;
        Ok(())
    }

    fn seed_if_empty(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM plataformas", [], |row| row.get(0)
        )?;
        if count > 0 {
            return Ok(());
        }

        conn.execute_batch(include_str!("../data/seed.sql"))?;
        Ok(())
    }

    pub fn get_plataformas(&self) -> Result<Vec<Plataforma>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, nombre, nombre_corto, fabricante, generacion, tipo, anio_lanzamiento, imagen_url
             FROM plataformas ORDER BY anio_lanzamiento"
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Plataforma {
                id: row.get(0)?,
                nombre: row.get(1)?,
                nombre_corto: row.get(2)?,
                fabricante: row.get(3)?,
                generacion: row.get(4)?,
                tipo: row.get(5)?,
                anio_lanzamiento: row.get(6)?,
                imagen_url: row.get(7)?,
            })
        })?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        Ok(result)
    }

    pub fn get_juegos(&self, plataforma_id: Option<i64>, busqueda: Option<String>) -> Result<Vec<JuegoConPlataforma>> {
        let conn = self.conn.lock().unwrap();

        let mut sql = String::from(
            "SELECT j.id, j.titulo, j.region, j.anio, j.genero, j.desarrollador,
                    j.publicador, j.descripcion,
                    COALESCE((SELECT url FROM imagenes WHERE id_juego = j.id AND tipo = 'cover' LIMIT 1), j.portada_url) as portada_url,
                    p.nombre as plataforma_nombre, p.nombre_corto, j.id_plataforma
             FROM juegos j
             JOIN plataformas p ON j.id_plataforma = p.id
             WHERE 1=1"
        );

        let mut param_values: Vec<String> = Vec::new();

        if let Some(pid) = plataforma_id {
            param_values.push(pid.to_string());
            sql.push_str(&format!(" AND j.id_plataforma = ?{}", param_values.len()));
        }

        if let Some(ref busqueda_str) = busqueda {
            if !busqueda_str.is_empty() {
                param_values.push(format!("%{}%", busqueda_str));
                sql.push_str(&format!(" AND j.titulo LIKE ?{}", param_values.len()));
            }
        }

        sql.push_str(" ORDER BY j.titulo LIMIT 200");

        let mut stmt = conn.prepare(&sql)?;

        let params_refs: Vec<&dyn rusqlite::types::ToSql> = param_values
            .iter()
            .map(|v| v as &dyn rusqlite::types::ToSql)
            .collect();

        let rows = stmt.query_map(params_refs.as_slice(), |row| {
            Ok(JuegoConPlataforma {
                id: row.get(0)?,
                titulo: row.get(1)?,
                region: row.get(2)?,
                anio: row.get(3)?,
                genero: row.get(4)?,
                desarrollador: row.get(5)?,
                publicador: row.get(6)?,
                descripcion: row.get(7)?,
                portada_url: row.get(8)?,
                plataforma_nombre: row.get(9)?,
                plataforma_nombre_corto: row.get(10)?,
                id_plataforma: row.get(11)?,
            })
        })?;

        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        Ok(result)
    }

    pub fn get_juego_detalle(&self, juego_id: i64) -> Result<(JuegoConPlataforma, Vec<Rom>)> {
        let conn = self.conn.lock().unwrap();

        let juego = conn.query_row(
            "SELECT j.id, j.titulo, j.region, j.anio, j.genero, j.desarrollador,
                    j.publicador, j.descripcion,
                    COALESCE((SELECT url FROM imagenes WHERE id_juego = j.id AND tipo = 'cover' LIMIT 1), j.portada_url) as portada_url,
                    p.nombre, p.nombre_corto, j.id_plataforma
             FROM juegos j
             JOIN plataformas p ON j.id_plataforma = p.id
             WHERE j.id = ?1",
            params![juego_id],
            |row| {
                Ok(JuegoConPlataforma {
                    id: row.get(0)?,
                    titulo: row.get(1)?,
                    region: row.get(2)?,
                    anio: row.get(3)?,
                    genero: row.get(4)?,
                    desarrollador: row.get(5)?,
                    publicador: row.get(6)?,
                    descripcion: row.get(7)?,
                    portada_url: row.get(8)?,
                    plataforma_nombre: row.get(9)?,
                    plataforma_nombre_corto: row.get(10)?,
                    id_plataforma: row.get(11)?,
                })
            }
        )?;

        let mut stmt = conn.prepare(
            "SELECT id, id_juego, nombre_archivo, tamano_bytes, md5, tipo
             FROM roms WHERE id_juego = ?1"
        )?;

        let rows = stmt.query_map(params![juego_id], |row| {
            Ok(Rom {
                id: row.get(0)?,
                id_juego: row.get(1)?,
                nombre_archivo: row.get(2)?,
                tamano_bytes: row.get(3)?,
                md5: row.get(4)?,
                tipo: row.get(5)?,
            })
        })?;

        let mut roms = Vec::new();
        for row in rows {
            roms.push(row?);
        }

        Ok((juego, roms))
    }

    pub fn get_fuentes(&self, rom_id: i64) -> Result<Vec<Fuente>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, id_rom, url, calidad, activo
             FROM fuentes WHERE id_rom = ?1 AND activo = 1"
        )?;
        let rows = stmt.query_map(params![rom_id], |row| {
            Ok(Fuente {
                id: row.get(0)?,
                id_rom: row.get(1)?,
                url: row.get(2)?,
                calidad: row.get(3)?,
                activo: row.get(4)?,
            })
        })?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        Ok(result)
    }

    pub fn get_imagenes(&self, juego_id: i64) -> Result<Vec<Imagen>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, id_juego, tipo, url, descripcion
             FROM imagenes WHERE id_juego = ?1
             ORDER BY tipo"
        )?;
        let rows = stmt.query_map(params![juego_id], |row| {
            Ok(Imagen {
                id: row.get(0)?,
                id_juego: row.get(1)?,
                tipo: row.get(2)?,
                url: row.get(3)?,
                descripcion: row.get(4)?,
            })
        })?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::time::SystemTime;

    fn setup_test_db() -> Database {
        let ts = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!("up_test_{}", ts));
        std::fs::create_dir_all(&dir).ok();
        Database::new(dir).expect("Failed to create test DB")
    }

    #[test]
    fn test_initialize_and_seed() {
        let db = setup_test_db();
        let plataformas = db.get_plataformas().expect("Failed to get plataformas");
        assert_eq!(plataformas.len(), 5, "Should have 5 platforms (PS2, N64, GC, PS1, GBA)");
    }

    #[test]
    fn test_get_all_games() {
        let db = setup_test_db();
        let juegos = db.get_juegos(None, None).expect("Failed to get juegos");
        assert!(!juegos.is_empty(), "Should have seeded games");
        assert!(juegos.len() >= 64, "Should have at least 64 games");
    }

    #[test]
    fn test_filter_by_platform() {
        let db = setup_test_db();
        let n64_games = db.get_juegos(Some(2), None).expect("Failed");
        assert!(!n64_games.is_empty(), "N64 should have games");
        for g in &n64_games {
            assert_eq!(g.id_plataforma, 2, "All games should be N64");
        }
    }

    #[test]
    fn test_search_games() {
        let db = setup_test_db();
        let results = db.get_juegos(None, Some("Zelda".to_string())).expect("Failed");
        assert!(!results.is_empty(), "Should find Zelda games");
        for g in &results {
            assert!(g.titulo.to_lowercase().contains("zelda"), "All results should contain Zelda");
        }
    }

    #[test]
    fn test_game_detail() {
        let db = setup_test_db();
        let (juego, roms) = db.get_juego_detalle(1).expect("Failed");
        assert_eq!(juego.id, 1);
        assert!(!roms.is_empty(), "Game should have at least one ROM");
    }

    #[test]
    fn test_fuentes_for_rom() {
        let db = setup_test_db();
        let fuentes = db.get_fuentes(1).expect("Failed");
        assert!(!fuentes.is_empty(), "ROM should have at least one source");
        assert_eq!(fuentes[0].calidad, "verified");
    }
}
