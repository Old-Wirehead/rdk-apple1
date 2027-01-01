//! Mémoire : programmes posés en RAM, 💾 Sauver, export PROM, pilote
//! `dump-memoire`.

use crate::i18n::tr;
use crate::{prom, trf, v1, MachineApple1};
use apple1_core::program;
use apple1_core::program::Program;
use rdk_pilotes::pilotes::dump_memoire::DumpMemoire;
use rdk_pilotes::{formats, Adresse, ErreurPilote, Resultat};
use std::ops::RangeInclusive;
use std::path::Path;

impl MachineApple1 {
    /// v1.0 (`ensure_ram`) : un programme au-delà des 8 Ko d'un Apple 1 de
    /// base (Football, Star Trek 2003, Life…) reçoit la RAM qu'il lui faut,
    /// comme une carte mémoire, jusqu'à la fin de sa plage la plus haute
    /// arrondie à 4 Ko (sous $C000 ; la GEN2 a déjà 48 Ko).
    pub(crate) fn assurer_ram(&mut self, blocs: &[(u16, Vec<u8>)]) -> Option<u32> {
        let c = self.m.board.config.clone();
        if c.color_card {
            return None;
        }
        let haut = blocs
            .iter()
            .map(|(a, o)| *a as u32 + o.len() as u32)
            .filter(|&e| e <= 0xC000)
            .max()?;
        let ko = haut.div_ceil(4096) * 4;
        if ko <= c.ram_kb {
            return None;
        }
        let mut c2 = c;
        c2.ram_kb = ko;
        self.m.board.apply_config(c2);
        Some(ko)
    }

    /// Range un programme en mémoire et retient ses plages.
    pub(crate) fn ranger(&mut self, blocs: &[(u16, Vec<u8>)]) -> Resultat<usize> {
        let n = self.poser(blocs)?;
        self.retenir_plages(blocs);
        Ok(n)
    }

    pub(crate) fn retenir_plages(&mut self, blocs: &[(u16, Vec<u8>)]) {
        self.dernieres_plages = blocs
            .iter()
            .filter(|(_, o)| !o.is_empty())
            .map(|(a, o)| (*a, (*a as usize + o.len() - 1) as u16))
            .collect();
    }

    /// Plages du dernier programme lancé ou chargé, écrites comme pour
    /// l'ACI (`004A.00FF 0C44.0FFF`) ; `None` s'il n'y en a pas.
    pub fn plages_du_dernier_programme(&self) -> Option<String> {
        (!self.dernieres_plages.is_empty()).then(|| {
            self.dernieres_plages
                .iter()
                .map(|(a, b)| apple1_core::tape::aci_range_text(*a, *b))
                .collect::<Vec<_>>()
                .join(" ")
        })
    }

    /// Pose des octets en mémoire, sans en faire le dernier programme (le
    /// BASIC en `$E000`).
    pub(crate) fn poser(&mut self, blocs: &[(u16, Vec<u8>)]) -> Resultat<usize> {
        if let Some(ko) = self.assurer_ram(blocs) {
            self.noter(trf!("RAM portée à {0} Ko pour ce programme", ko));
        }
        let mut total = 0;
        for (a, o) in blocs {
            if self.m.load(*a, o) > 0 {
                return Err(self.erreur(trf!(
                    "pas de RAM pour ${0}-${1}",
                    format!("{:04X}", a),
                    format!("{:04X}", (*a as usize + o.len().max(1) - 1) as u16)
                )));
            }
            total += o.len();
        }
        Ok(total)
    }

    /// Image Intel HEX d'une plage de la mémoire dans `PROM/` de la
    /// bibliothèque (programmateur sans fenêtre).
    pub fn exporter_prom(&mut self, debut: u16, fin: u16) -> Result<String, String> {
        let dossier = self.bibliotheque().join(prom::DOSSIER);
        let fichier = dossier.join(format!("prom-{debut:04X}-{fin:04X}.hex"));
        let octets = self.m.dump(debut, fin);
        prom::ecrire_fichier(&fichier, debut as u32, &octets)?;
        Ok(trf!(
            "image PROM ${0}-${1} écrite en Intel HEX : {2} (programmateur d'EPROM : minipro)",
            format!("{:04X}", debut),
            format!("{:04X}", fin),
            fichier.display()
        ))
    }

    /// Lecture sans effet de bord de la mémoire (fenêtres).
    pub fn lire(&self, a: u16) -> u8 {
        self.m.board.peek(a)
    }

    /// Sauve des plages de la mémoire (v1.0 : bouton 💾 Sauver). Le format
    /// suit l'extension : `.woz` (dump du Woz Monitor), `.wav` / `.aiff`
    /// (cassette ACI), `.bin`, `.prg`, `.hex` (Intel HEX) ou `.dump`.
    ///
    /// Les plages se lisent comme pour l'ACI (#18) : `4A.FF` est refusé,
    /// car la ROM de l'ACI le lirait `$004A-$4AFF` ; il faut `004A.00FF`.
    pub fn sauver(&mut self, chemin: &Path, plages: &str) -> Result<String, String> {
        let liste = v1::params::parse_aci_ranges(plages)?;
        if liste.is_empty() {
            return Err(tr("indiquez au moins une plage (ex. 0300.03FF)").into());
        }
        let mut p = Program::default();
        for (a, b) in liste {
            p.blocks.push((a, self.m.dump(a, b)));
        }
        if let Some(d) = chemin.parent() {
            std::fs::create_dir_all(d).map_err(|e| trf!("{0} : {1}", d.display(), e))?;
        }
        let ext = chemin
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let blocs: Vec<rdk_pilotes::BlocMemoire> = p
            .blocks
            .iter()
            .map(|(a, o)| rdk_pilotes::BlocMemoire {
                adresse: *a as u32,
                octets: o.clone(),
            })
            .collect();
        let ecrire = |t: String| {
            std::fs::write(chemin, t).map_err(|e| trf!("{0} : {1}", chemin.display(), e))
        };
        match ext.as_str() {
            "hex" => ecrire(formats::ecrire_intel_hex(&blocs))?,
            "dump" => ecrire(formats::ecrire_dump(&blocs))?,
            "txt" | "mon" | "apl" => {
                return Err(trf!(
                ".{0} est lu par compatibilité, plus écrit : choisissez .woz (dump du Woz Monitor)",
                ext
            ))
            }
            "woz" | "wav" | "aif" | "aiff" | "bin" | "prg" => {
                let o = apple1_core::aciwav::ExportOptions {
                    timing: self.m.board.config.timing,
                    ..Default::default()
                };
                program::save_file(chemin, &p, &o)?;
            }
            _ => {
                return Err(format!(
                    "extension inconnue « .{ext} » : .woz, .wav, .aiff, .bin, .prg, .hex ou .dump"
                ))
            }
        }
        let k = program::kind_of(chemin, None);
        Ok(if k == program::Kind::Wav {
            trf!(
                "cassette écrite : {0} (pour la relire : C100R puis {1})",
                chemin.display(),
                p.aci_read_command()
            )
        } else {
            trf!("{0} octets écrits : {1}", p.total_len(), chemin.display())
        })
    }
}

impl DumpMemoire for MachineApple1 {
    fn dump_plage(&self) -> RangeInclusive<Adresse> {
        0..=0xFFFF
    }
    /// v1.0 : raccourcis ZP, $0200 (tampon du clavier), $0300 (programmes),
    /// $E000 (BASIC) ; le bouton PC est ajouté par l'interface commune.
    fn dump_signets(&self) -> Vec<(String, Adresse)> {
        vec![
            ("ZP".to_string(), 0x0000),
            ("$0200".to_string(), 0x0200),
            ("$0300".to_string(), 0x0300),
            ("$E000".to_string(), 0xE000),
        ]
    }
    fn dump_lire(&self, adresse: Adresse) -> Option<u8> {
        (adresse <= 0xFFFF).then(|| self.m.board.peek(adresse as u16))
    }
    fn dump_ecrire(&mut self, adresse: Adresse, valeur: u8) -> Resultat<()> {
        if adresse > 0xFFFF {
            return Err(ErreurPilote::AdresseInvalide(adresse));
        }
        if self.m.board.poke(adresse as u16, valeur) {
            Ok(())
        } else {
            Err(ErreurPilote::LectureSeule(adresse))
        }
    }
}
