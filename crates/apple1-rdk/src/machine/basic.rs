//! BASIC de la machine : Integer BASIC d'origine ou RDK G2 Basic, listings
//! posés en mémoire, pilote `rom-machine`.

use crate::i18n::tr;
use crate::{trf, MachineApple1, FICHIER_BASIC, TAILLE_BASIC, VARIABLE_BASIC};
use apple1_core::{debug, g2basic, intbasic};
use rdk_pilotes::{
    JeuRom, Machine, ModeRom, Resultat, RomAttendue, RomMachine, RomTrouvee, VerdictRom,
};
use std::path::Path;

/// Touches d'un listing BASIC (v1.0 : `build::basic_keys`) : `E000R`, puis
/// chaque ligne non vide en majuscules.
pub fn touches_basic(listing: &str) -> String {
    let mut k = String::from("E000R\r");
    for l in listing.lines() {
        let l = l.trim_end();
        if l.trim().is_empty() {
            continue;
        }
        k.push_str(&l.to_ascii_uppercase());
        k.push('\r');
    }
    k
}

pub(crate) trait Facultative {
    fn facultative(self) -> Self;
}

impl Facultative for RomAttendue {
    /// Le BASIC d'origine est facultatif : sans lui, RDK G2 Basic (Émulation).
    fn facultative(mut self) -> Self {
        self.obligatoire = false;
        self
    }
}

/// Un fichier de 4 Ko du dossier ROM, autre que `integer_basic.bin`, qui
/// porte la signature de l'Integer BASIC d'origine : son nom.
pub fn basic_sous_un_autre_nom(dossier: &Path) -> Option<String> {
    std::fs::read_dir(dossier)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n != FICHIER_BASIC))
        .filter(|p| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() == 4096))
        .find(|p| std::fs::read(p).is_ok_and(|o| MachineApple1::reconnaitre_basic(&o).is_ok()))
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
}

impl MachineApple1 {
    /// Est-ce l'Integer BASIC d'origine ? 4096 octets, `JMP` en tête, la
    /// signature de son interpréteur en `$E86B` (comme `debug::basic_present`
    /// de la v1.0), et pas RDK G2 Basic.
    pub fn reconnaitre_basic(octets: &[u8]) -> Result<(), String> {
        if octets.len() != TAILLE_BASIC {
            return Err(trf!(
                "{0} octets au lieu de {1}",
                octets.len(),
                TAILLE_BASIC
            ));
        }
        let lire = |a: u16| octets[(a - 0xE000) as usize];
        if g2basic::present(&lire) {
            return Err(tr("c'est RDK G2 Basic, déjà intégré (mode Émulation)").into());
        }
        if octets[0] != 0x4C || !debug::basic_present(&lire) {
            return Err(tr("ce n'est pas l'Integer BASIC de l'Apple 1 (signature absente)").into());
        }
        Ok(())
    }

    /// Un BASIC (RDK G2 Basic ou celui d'origine) est-il en mémoire en `$E000` ?
    pub fn basic_present(&self) -> bool {
        debug::basic_present(&|a| self.m.board.peek(a))
    }

    /// RDK G2 Basic est-il en mémoire ?
    pub fn g2_present(&self) -> bool {
        g2basic::present(&|a| self.m.board.peek(a))
    }

    /// Range en `$E000` le BASIC choisi (v1.0 : `ensure_basic`) : RDK G2 Basic
    /// intégré par défaut, sinon la copie du BASIC d'origine de l'utilisateur.
    pub(crate) fn assurer_basic(&mut self) -> Resultat<()> {
        if self.opts.basic_g2 {
            if self.basic_present() {
                return Ok(());
            }
            let p = g2basic::program();
            return self.poser(&p.blocks).map(|_| ());
        }
        if self.basic_present() && !self.g2_present() {
            return Ok(());
        }
        let Some(octets) = self.basic_reel.clone() else {
            return Err(self.erreur(format!("BASIC d'origine absent : il n'est pas fourni (propriétaire). Copiez votre {FICHIER_BASIC} (4 Ko) dans {}, ou donnez son chemin dans {VARIABLE_BASIC} ; ou repassez en « Émulation » (RDK G2 Basic).", self.bibliotheque().join(rdk_pilotes::pilotes::rom_machine::DOSSIER_ROM).display())));
        };
        self.ranger_basic(&octets).map_err(|e| self.erreur(e))
    }

    /// Range une image de 4 Ko du BASIC en `$E000` (premier octet `JMP`).
    pub fn ranger_basic(&mut self, octets: &[u8]) -> Result<(), String> {
        if octets.len() != 4096 || octets[0] != 0x4C {
            return Err(trf!(
                "image du BASIC invalide ({0} octets, il en faut 4096 commençant par JMP)",
                octets.len()
            ));
        }
        if self.m.load(0xE000, octets) > 0 {
            return Err(tr("pas de RAM en $E000").into());
        }
        Ok(())
    }

    /// Contrôle du listing (même analyse que le pilote `syntaxe-basic`).
    fn verifier_basic(&mut self, texte: &str) -> Resultat<usize> {
        let l = intbasic::tokenize(texte);
        if let Some(e) = l.errors.first() {
            return Err(self.erreur(trf!("{0} erreur(s) BASIC ; {1}", l.errors.len(), e)));
        }
        if l.lines.is_empty() {
            return Err(self.erreur(tr("aucune ligne BASIC numérotée")));
        }
        Ok(l.lines.len())
    }

    /// Comme la v1.0 (`run_source`) : le BASIC choisi en `$E000`, RESET, puis
    /// le listing tapé au clavier (`E000R`, les lignes en majuscules) et,
    /// après une pause au hasard (graine de RND), `RUN`.
    /// ▶ Lancer et ⬇ RAM d'un BASIC, **comme la v1.0** (`editor_run`) : le
    /// listing est tokenisé, LOMEM et HIMEM sont choisis d'après sa taille
    /// (`intbasic::layout` : 8 Ko avec LOMEM $0800 ou $0300, puis 12, 16 ou
    /// 32 Ko), la RAM est agrandie si besoin, le programme et sa page zéro
    /// sont posés en mémoire, puis `E2B3R` (démarrage à chaud du BASIC) et,
    /// pour Lancer, `RUN`.
    ///
    /// Correction de rdk-apple1#17, point 1 : la 2.0 tapait le listing au
    /// clavier, dans la mémoire par défaut de l'Integer BASIC (LOMEM $0800,
    /// HIMEM $1000) : `*** MEM FULL ERR` dès 2 Ko, et une minute et demie de
    /// frappe pour 94 lignes.
    pub(crate) fn taper_basic(&mut self, texte: &str, lancer: bool) -> Resultat<String> {
        let n = self.verifier_basic(texte)?;
        let l = intbasic::tokenize(texte);
        let (lomem, himem) = intbasic::layout(l.size(), None);
        let image = intbasic::Image::build(&l.lines, lomem, himem).map_err(|_| {
            self.erreur(trf!(
                "programme trop grand : {0} octets pour {1} de mémoire",
                l.size(),
                himem - lomem
            ))
        })?;
        self.machine_reset();
        self.m.run_cycles(20_000);
        self.assurer_basic()?;
        self.ranger(&image.blocks())?;
        self.m
            .type_text(if lancer { "E2B3R\rRUN\r" } else { "E2B3R\r" });
        self.erreurs.clear();
        let basic = if self.g2_present() {
            tr("RDK G2 Basic")
        } else {
            tr("Integer BASIC")
        };
        Ok(trf!(
            "{0} : {1} ligne(s), {2} octets, LOMEM ${3}, HIMEM ${4} ({5} Ko), {6} octets libres pour les variables ; E2B3R{7}",
            basic,
            n,
            l.size(),
            format!("{:04X}", image.lomem),
            format!("{:04X}", image.himem),
            image.ram_kb(),
            image.free(),
            if lancer {
                tr(" puis RUN")
            } else {
                tr(" ; tapez RUN ou LIST")
            }
        ))
    }

    /// Range le BASIC du mode choisi en `$E000`, même si un autre y est.
    fn assurer_basic_neuf(&mut self) -> Resultat<()> {
        if self.opts.basic_g2 {
            if self.g2_present() {
                return Ok(());
            }
            let p = g2basic::program();
            return self.poser(&p.blocks).map(|_| ());
        }
        match self.basic_reel.clone() {
            Some(o) => self.ranger_basic(&o).map_err(|e| self.erreur(e)),
            None => self.assurer_basic(),
        }
    }
}

/// 0.1.5 : pilote `rom-machine`. Woz Monitor, ACI et 2513 sont toujours
/// là ; le bouton commun choisit le BASIC rangé en `$E000` : « ROM réelle »
/// = votre Integer BASIC d'origine (reconnu par sa signature), « Émulation »
/// = RDK G2 Basic intégré (défaut de la v1.0).
impl RomMachine for MachineApple1 {
    fn rom_identifier(&mut self, _jeu: &JeuRom, roms: &[RomTrouvee]) -> VerdictRom {
        let Some(r) = roms.iter().find(|r| r.attendue.fichier == FICHIER_BASIC) else {
            return VerdictRom::non_reconnues(tr("aucun BASIC d'origine déclaré"));
        };
        if !r.presente() {
            let ou = self
                .bibliotheque()
                .join(rdk_pilotes::pilotes::rom_machine::DOSSIER_ROM);
            // une copie sous un autre nom (« apple1basic.bin »…) est
            // reconnue à sa signature : on dit comment la renommer
            // (rdk-apple1#17, point 3 ; rien n'est renommé sans l'utilisateur)
            if let Some(autre) = basic_sous_un_autre_nom(&ou) {
                return VerdictRom::non_reconnues(trf!(
                    "{0} est votre Integer BASIC d'origine, mais sous un autre nom : renommez-le en {1} (dans {2}), puis « Rechercher les ROM » dans ⚙ Préférences → ROM",
                    autre,
                    FICHIER_BASIC,
                    ou.display()
                ));
            }
            return VerdictRom::non_reconnues(trf!("Integer BASIC d'origine absent (non fourni) : copiez votre {0} dans {1} ; en attendant, RDK G2 Basic", FICHIER_BASIC, ou.display()));
        }
        match Self::reconnaitre_basic(&r.octets) {
            Ok(()) => VerdictRom::reconnues(tr("Integer BASIC d'origine reconnu")),
            Err(e) => VerdictRom::non_reconnues(trf!("{0} : {1}", FICHIER_BASIC, e)),
        }
    }
    fn rom_appliquer(&mut self, mode: ModeRom, roms: &[RomTrouvee]) -> Resultat<String> {
        let reel = roms
            .iter()
            .find(|r| r.attendue.fichier == FICHIER_BASIC && r.presente())
            .map(|r| r.octets.clone())
            .filter(|o| Self::reconnaitre_basic(o).is_ok());
        let (mode, msg) = match (mode, reel) {
            (ModeRom::RomReelle, Some(o)) => {
                self.basic_reel = Some(o);
                self.opts.basic_g2 = false;
                (
                    ModeRom::RomReelle,
                    tr("ROM réelle : Integer BASIC d'origine en $E000"),
                )
            }
            _ => {
                self.opts.basic_g2 = true;
                (ModeRom::Emulation, tr("Émulation : RDK G2 Basic en $E000"))
            }
        };
        self.mode_rom = mode;
        // redémarrage propre : le BASIC choisi remplace celui qui était en mémoire
        if self.basic_present() {
            let _ = self.assurer_basic_neuf();
        }
        self.machine_reset();
        self.erreurs.clear();
        self.noter(msg);
        Ok(msg.to_string())
    }
}
