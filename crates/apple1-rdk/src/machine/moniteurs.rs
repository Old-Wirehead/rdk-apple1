//! Images des moniteurs monochrome et couleur (pilotes `video-couleur` et
//! `video-numerique`).

use crate::options::SourceCouleur;
use crate::{contrat_1_1, couleur, crt, ecran, MachineApple1};
use rdk_pilotes::pilotes::video_couleur::VideoCouleur;
use rdk_pilotes::pilotes::video_numerique::VideoNumerique;
use rdk_pilotes::{CouleurPalette, ImageVideo, Moniteur};

impl MachineApple1 {
    /// Phosphore choisi (fenêtres : aperçu de l'art ASCII).
    pub fn phosphore(&self) -> crt::Phosphore {
        self.opts.phosphore
    }
}

/// v1.0 : deux écrans, le terminal de l'Apple 1 (moniteur monochrome) et
/// l'écran de la carte GEN2 ou P-LAB (moniteur couleur). L'interface commune
/// montre les deux moniteurs ; sans carte branchée, le moniteur couleur n'a
/// pas d'image (« non branché »).
impl VideoCouleur for MachineApple1 {
    fn couleur_disponible(&self) -> bool {
        true
    }
    fn palette(&self) -> Vec<CouleurPalette> {
        couleur::palette()
    }
    fn brancher_moniteur(&mut self, moniteur: Moniteur) {
        self.moniteur = moniteur;
    }
    fn moniteur_branche(&self) -> Moniteur {
        self.moniteur
    }
    /// 0.1.6 : phosphore vert (défaut de la v1.0), blanc ou ambre.
    fn phosphore_monochrome(&self) -> Option<rdk_pilotes::Phosphore> {
        Some(self.opts.phosphore.couleurs())
    }
}

impl VideoNumerique for MachineApple1 {
    fn image(&mut self, moniteur: Moniteur) -> Option<ImageVideo> {
        match moniteur {
            Moniteur::Monochrome => {
                let i = ecran::image(&self.m);
                Some(
                    self.tube_mono
                        .image(i, &self.opts.ecran, self.opts.phosphore.tau(), false),
                )
            }
            Moniteur::Couleur => {
                let i = match self.source_couleur()? {
                    SourceCouleur::Gen2 => {
                        couleur::image_gen2(&self.m, self.opts.accolades_grasses)
                    }
                    SourceCouleur::Plab => couleur::image_plab(&self.m),
                };
                Some(
                    self.tube_couleur
                        .image(i, &self.opts.ecran, crt::TAU_COULEUR, true),
                )
            }
        }
    }
    /// Contrat 1.1.0 : cases « vintage » dans les fenêtres d'écran.
    fn reglages_ecran(&self, moniteur: Moniteur) -> Vec<rdk_pilotes::ReglageEcran> {
        contrat_1_1::reglages(moniteur, &self.opts.ecran, self.opts.phosphore)
    }
    fn regler_ecran(&mut self, _moniteur: Moniteur, id: &str, valeur: &rdk_pilotes::ValeurReglage) {
        if contrat_1_1::regler(&mut self.opts.ecran, &mut self.opts.phosphore, id, valeur) {
            self.enregistrer_reglages();
        }
    }
}
