//! Cartes GEN2 et P-LAB, image CodeTank, et boutons de périphériques.

use crate::i18n::tr;
use crate::options::SourceCouleur;
use crate::{
    fenetres, trf, MachineApple1, BOUTON_ACCOLADES, BOUTON_ASCII, BOUTON_CHARGEMENT_CASSETTE,
    BOUTON_CODETANK, BOUTON_ECRAN_VINTAGE, BOUTON_EXEMPLES, BOUTON_GEN2, BOUTON_GEN2_50HZ,
    BOUTON_GITHUB, BOUTON_OSCILLOSCOPE, BOUTON_PLAB, BOUTON_PLAB_NMI, BOUTON_REGLAGES_ECRAN,
    BOUTON_REGLAGES_PROGRAMME, BOUTON_SAUVER, BOUTON_SOURCE, CODETANK_MAX, CONFIG_GEN2,
    CONFIG_PLAB, DOSSIER_PLAB,
};
use std::path::{Path, PathBuf};

/// rdk-apple1#31 : commutateurs de la GEN2 en texte, page 1, sans mélange.
fn texte_page_1(g: &mut apple1_core::gen2::Gen2) {
    g.flip(0b001); // SS_TEXT
    g.flip(0b100); // SS_PAGE1
    g.flip(0b010); // SS_FULL (pas de mélange)
}

impl MachineApple1 {
    /// Branche les cartes de `opts` sur la machine (v1.0 : `sync_cards`).
    pub(crate) fn appliquer_cartes(&mut self) {
        let mut c = self.m.board.config.clone();
        c.color_card = self.opts.gen2;
        c.color_50hz = self.opts.gen2_50hz;
        c.plab_card = self.opts.plab;
        c.plab_nmi = self.opts.plab_nmi;
        c.codetank = None;
        if let Some(p) = self.opts.codetank.clone() {
            match std::fs::read(&p) {
                Ok(b) if !b.is_empty() && b.len() <= CODETANK_MAX => c.codetank = Some(b),
                Ok(b) => {
                    let _ = self.erreur(trf!(
                        "{0} : {1} octets ({2} max)",
                        p.display(),
                        b.len(),
                        CODETANK_MAX
                    ));
                }
                Err(e) => {
                    let _ = self.erreur(trf!("{0} : {1}", p.display(), e));
                }
            }
        }
        // rdk-apple1#31 : une GEN2 qu'on branche démarre en texte, page 1
        // (manuel § 5.2), et non dans l'état HIRES de la mise sous tension
        // du noyau v1.0 (écran couleur noir) ; RESET ne touche pas aux
        // commutateurs
        let gen2_branchee = c.color_card && !self.m.board.config.color_card;
        self.m.board.apply_config(c);
        if gen2_branchee {
            texte_page_1(&mut self.m.board.gen2);
        }
        self.m.board.vdp_changed_config();
    }

    /// Change un réglage par son bouton de périphérique (comme les cases
    /// des Préférences et la barre « Cartes » de la v1.0).
    pub fn basculer(&mut self, id: &str) {
        self.erreurs.clear();
        let o = &mut self.opts;
        let msg = match id {
            BOUTON_GEN2 => {
                o.gen2 = !o.gen2;
                if o.gen2 {
                    o.source = SourceCouleur::Gen2;
                    trf!("carte couleur GEN2 branchée (RAM $0000-$BFFF) : son image va au moniteur couleur (configuration « {0} »)", CONFIG_GEN2)
                } else {
                    tr("carte couleur GEN2 débranchée").to_string()
                }
            }
            BOUTON_GEN2_50HZ => {
                o.gen2_50hz = !o.gen2_50hz;
                format!(
                    "GEN2 : {}",
                    if o.gen2_50hz {
                        tr("50 Hz (PAL)")
                    } else {
                        tr("60 Hz (NTSC)")
                    }
                )
            }
            BOUTON_ACCOLADES => {
                o.accolades_grasses = !o.accolades_grasses;
                trf!(
                    "GEN2 : accolades {0}",
                    if o.accolades_grasses {
                        tr("grasses")
                    } else {
                        tr("fines")
                    }
                )
            }
            BOUTON_PLAB => {
                o.plab = !o.plab;
                if o.plab {
                    if !o.gen2 {
                        o.source = SourceCouleur::Plab;
                    }
                    trf!("carte P-LAB branchée (TMS9918A en $CC00-$CC01) : son image va au moniteur couleur (configuration « {0} »)", CONFIG_PLAB)
                } else {
                    tr("carte P-LAB débranchée").to_string()
                }
            }
            BOUTON_PLAB_NMI => {
                o.plab_nmi = !o.plab_nmi;
                trf!(
                    "P-LAB : cavalier NMI {0}",
                    if o.plab_nmi {
                        tr("posé")
                    } else {
                        tr("retiré")
                    }
                )
            }
            BOUTON_SOURCE => {
                o.source = if o.source == SourceCouleur::Gen2 {
                    SourceCouleur::Plab
                } else {
                    SourceCouleur::Gen2
                };
                trf!(
                    "moniteur couleur : carte {0}",
                    if o.source == SourceCouleur::Gen2 {
                        "GEN2"
                    } else {
                        "P-LAB"
                    }
                )
            }
            BOUTON_ECRAN_VINTAGE => {
                o.ecran.actif = !o.ecran.actif;
                trf!(
                    "écran vintage {0}",
                    if o.ecran.actif {
                        tr("allumé")
                    } else {
                        tr("éteint")
                    }
                )
            }
            BOUTON_CHARGEMENT_CASSETTE => {
                o.cassette = !o.cassette;
                if o.cassette {
                    tr("chargement 📼 par la cassette : RESET, C100R puis lecture de l'ACI en temps réel").to_string()
                } else {
                    tr("chargement ⚡ rapide : le programme va directement en mémoire").to_string()
                }
            }
            BOUTON_REGLAGES_ECRAN => {
                self.fenetres.ecran = !self.fenetres.ecran;
                return;
            }
            BOUTON_ASCII => {
                self.fenetres.ascii.ouvert = !self.fenetres.ascii.ouvert;
                return;
            }
            BOUTON_SAUVER => {
                self.fenetres.sauver.ouvert = !self.fenetres.sauver.ouvert;
                return;
            }
            BOUTON_OSCILLOSCOPE => {
                o.oscilloscope = !o.oscilloscope;
                if o.oscilloscope {
                    tr("oscilloscope de la cassette : il s'ouvre quand la cassette avance")
                        .to_string()
                } else {
                    tr("oscilloscope de la cassette masqué").to_string()
                }
            }
            BOUTON_REGLAGES_PROGRAMME => {
                if self.fenetres.reglages.ouvert {
                    self.fenetres.reglages.ouvert = false;
                } else {
                    let c = self.dernier_chemin.clone();
                    self.fenetres.reglages.ouvrir(c.as_deref());
                }
                return;
            }
            BOUTON_GITHUB => {
                self.fenetres.github.ouvert = !self.fenetres.github.ouvert;
                return;
            }
            BOUTON_EXEMPLES => {
                match fenetres::installer_exemples(&self.dossier, &self.bibliotheque()) {
                    Ok(m) => self.noter(m),
                    Err(e) => {
                        let _ = self.erreur(e);
                    }
                }
                return;
            }
            BOUTON_CODETANK => {
                if o.codetank.is_some() {
                    o.codetank = None;
                    tr("P-LAB : image CodeTank retirée").to_string()
                } else {
                    match self.chercher_codetank() {
                        Some(p) => {
                            let m = trf!(
                                "P-LAB : image CodeTank {0} chargée en $4000-$7FFF",
                                p.display()
                            );
                            self.opts.codetank = Some(p);
                            m
                        }
                        None => {
                            let _ = self.erreur(format!("CodeTank : posez votre image (.bin ou .rom, {CODETANK_MAX} octets au plus) dans {} puis recliquez", self.bibliotheque().join(DOSSIER_PLAB).display()));
                            return;
                        }
                    }
                }
            }
            _ => return,
        };
        self.appliquer_cartes();
        self.enregistrer_options();
        if self.erreurs.is_empty() {
            self.noter(msg);
        }
    }

    /// Première image CodeTank de `P-LAB/` dans la bibliothèque (par ordre
    /// alphabétique), sinon dans l'ancienne bibliothèque du kit `Biblio/P-LAB/`.
    pub fn chercher_codetank(&self) -> Option<PathBuf> {
        [
            self.bibliotheque().join(DOSSIER_PLAB),
            self.dossier.join("Biblio").join(DOSSIER_PLAB),
        ]
        .into_iter()
        .find_map(|d| Self::premiere_image(&d))
    }

    fn premiere_image(d: &Path) -> Option<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(d)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                matches!(ext.as_str(), "bin" | "rom")
                    && p.metadata()
                        .map(|m| m.len() > 0 && m.len() <= CODETANK_MAX as u64)
                        .unwrap_or(false)
            })
            .collect();
        v.sort();
        v.into_iter().next()
    }

    /// Carte dont l'image va au moniteur couleur.
    pub fn source_couleur(&self) -> Option<SourceCouleur> {
        match (self.opts.gen2, self.opts.plab) {
            (true, true) => Some(self.opts.source),
            (true, false) => Some(SourceCouleur::Gen2),
            (false, true) => Some(SourceCouleur::Plab),
            (false, false) => None,
        }
    }
}

#[cfg(test)]
mod tests_lot4 {
    use super::*;

    /// rdk-apple1#31 : après la mise sous tension (HIRES), texte page 1.
    #[test]
    fn gen2_branchee_en_texte_page_1() {
        let mut g = apple1_core::gen2::Gen2::new(false);
        assert!(!g.modes().text);
        texte_page_1(&mut g);
        let m = g.modes();
        assert!(m.text && !m.page2 && !m.mixed, "{m:?}");
    }
}
