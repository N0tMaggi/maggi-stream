import type { EnhanceGroup, EnhanceKey } from "./enhance.ts";
import type { OPTION_HELP } from "./enhance-help.ts";

interface ControlText {
  label: string;
  description: string;
  help: string;
}

/** Everything a user reads about the picture settings, in one language. */
export interface PictureText {
  groups: Readonly<Record<EnhanceGroup, { label: string; help: string }>>;
  controls: Readonly<Record<EnhanceKey, ControlText>>;
  options: {
    readonly [K in keyof typeof OPTION_HELP]: Readonly<Record<keyof (typeof OPTION_HELP)[K], { label: string; help: string }>>;
  };
  /** By preset id. */
  presets: Readonly<Record<string, { name: string; description: string }>>;
}

export const PICTURE_TEXT_DE: PictureText = {
  groups: {
    frame: { label: "Bildformat", help: "Legt fest, wie der Film auf deinem Bildschirm sitzt. Wirkt mit beiden Engines. Presets lassen es, wie es ist." },
    engine: { label: "Engine", help: "Legt fest, wer das Bild bearbeitet: dein Grafiktreiber oder maggi-stream." },
    scaling: { label: "Hochskalieren", help: "Vergrößert den Film. Die Zielauflösung legt fest, wie weit." },
    cleanup: { label: "Bereinigen", help: "Entfernt Schäden durch Komprimierung, bevor das Bild vergrößert wird." },
    detail: { label: "Details", help: "Lässt das vergrößerte Bild knackiger wirken." },
    grain: { label: "Filmkorn", help: "Fügt die feine, bewegte Struktur von echtem Film hinzu." },
    color: { label: "Farbe", help: "Passt Licht und Farbe an deinen Bildschirm und Geschmack an." },
  },
  controls: {
    fit: {
      label: "Einpassung",
      description: "Was passiert, wenn Film und Bildschirm verschieden geformt sind.",
      help: "Ein alter 4:3-Film hat nicht die Form eines breiten Bildschirms, und ein Kinofilm ist oft breiter als er. Hier wählst du zwischen Balken, abgeschnittenen Rändern und Verzerrung. Bleiben mit „Füllen“ schwarze Balken sichtbar, gehören sie zur Datei: Dann hilft „Zoom“.",
    },
    aspect: {
      label: "Seitenverhältnis",
      description: "Korrigiert Filme, die gestaucht oder gestreckt aussehen.",
      help: "Nur nötig, wenn Gesichter oder Kreise zu breit oder zu schmal aussehen, weil in der Datei die falsche Form steht. Das ganze Bild wird in die gewählte Form gebracht. Mit „Strecken“ hat es keine Wirkung. Um Balken bei einem Film loszuwerden, der richtig aussieht, nimm stattdessen „Einpassung“.",
    },
    zoom: {
      label: "Zoom",
      description: "Vergrößert das Bild und schiebt so schwarze Balken hinaus.",
      help: "Manche Dateien enthalten schwarze Balken als Teil des Bildes. Erhöhe den Zoom, bis sie weg sind. Das Bild wächst gleichmäßig aus der Mitte, und was den Bildschirm verlässt, wird abgeschnitten. Ein 2,39:1-Film in einer 16:9-Datei braucht auf einem ebenso breiten Bildschirm etwa 1,35. Untertitel, die der Player selbst zeichnet, bleiben immer ganz sichtbar.",
    },
    engine: {
      label: "Engine",
      description: "Wer das Bild verbessert.",
      help: "Das ist der Hauptschalter. Die meisten Einstellungen in den Gruppen darunter wirken nur mit „Eigene“. „Bildformat“ wirkt mit beiden, „Zielauflösung“ auch mit RTX Super Resolution. Alles läuft live auf deiner Grafikkarte, die Datei auf dem Server wird nie verändert.",
    },
    rtxSuperResolution: {
      label: "RTX Super Resolution",
      description: "Braucht eine RTX-Karte und eingeschaltete Super Resolution in der NVIDIA App.",
      help: "Das KI-Upscaling von NVIDIA. Es vergrößert das Bild und glättet Schäden durch Komprimierung. Es wirkt mit beiden Engines: Mit „Eigene“ läuft es zuerst, und die Einstellungen darunter verfeinern das Ergebnis. Es bewirkt nichts, wenn der Film schon die Zielauflösung hat.",
    },
    rtxHdr: {
      label: "RTX HDR",
      description: "Wandelt SDR in HDR um. Braucht einen HDR-Bildschirm und eingeschaltetes HDR in Windows.",
      help: "Normale Filme nutzen damit Helligkeit und Farben eines HDR-Bildschirms. Das Ergebnis ist geschätzt und kann kräftiger aussehen, als es gedacht war. Filme, die schon HDR haben, bleiben unverändert.",
    },
    targetResolution: {
      label: "Zielauflösung",
      description: "Wie fein das Bild berechnet wird.",
      help: "„Automatisch“ berechnet genau so viele Pixel, wie der Film auf deinem Bildschirm einnimmt. Ein Bildschirm kann nicht mehr Pixel zeigen, als er hat: Ein höheres Ziel wird größer berechnet und dann verkleinert. Das glättet Kanten, bringt aber keine zusätzlichen Details. Ein niedrigeres Ziel spart Grafikleistung und wirkt weicher. Das Bild behält seine Form und wird in das Ziel eingepasst, und nur der sichtbare Teil zählt. Wirkt mit der Engine „Eigene“ und mit RTX Super Resolution. Die Website senkt den Wert selbst, wenn deine Grafikkarte nicht hinterherkommt.",
    },
    upscaler: {
      label: "Upscaler",
      description: "Wie fehlende Pixel ergänzt werden.",
      help: "Ein Film in 720p hat viel weniger Pixel als dein Bildschirm. Der Upscaler bestimmt, wie die fehlenden berechnet werden. Er bewirkt nichts, wenn der Film nicht vergrößert wird.",
    },
    antiRinging: {
      label: "Anti-Ringing",
      description: "Unterdrückt Säume an harten Kanten.",
      help: "Beim Vergrößern und Schärfen können dünne helle oder dunkle Linien neben harten Kanten entstehen, zum Beispiel um Untertitel im Bild. Höhere Werte unterdrücken sie, niedrigere wirken etwas knackiger. Auf den Upscaler „Bilinear“ selbst hat es keinen Einfluss.",
    },
    deblock: {
      label: "Blöcke entfernen",
      description: "Glättet die Vierecke, die starke Komprimierung hinterlässt.",
      help: "Stark komprimierte Filme zeigen kleine Vierecke, meist in dunklen oder schnellen Szenen. Diese Einstellung glättet deren Ränder. Etwa 25 passt für die meisten Filme, 80 ist für sehr schlechte Dateien gedacht. Zu viel macht Flächen weich.",
    },
    denoise: {
      label: "Entrauschen",
      description: "Entfernt Bildrauschen. Hohe Werte machen feine Strukturen weich.",
      help: "Beruhigt flimmerndes Rauschen und erhält dabei die Kanten. Hilft bei alten oder dunklen Aufnahmen. Zu viel lässt Haut und Stoff wie Plastik aussehen, fang also mit etwa 20 an.",
    },
    deband: {
      label: "Streifen glätten",
      description: "Glättet sichtbare Stufen in Himmel und dunklen Verläufen.",
      help: "Macht aus sichtbaren Streifen in Himmel, Nebel und dunklen Wänden wieder einen gleichmäßigen Verlauf. Bis etwa 60 meist unbedenklich, darüber können sehr feine Strukturen verloren gehen.",
    },
    sharpen: {
      label: "Schärfen",
      description: "Verstärkt Kanten, die schon da sind.",
      help: "Erhöht den Kontrast an Kanten, damit sie knackiger wirken. Details, die in der Datei fehlen, kann es nicht zurückholen. Wo Komprimierungsblöcke erkannt werden, hält es sich zurück. Etwa 30 ist dezent, über 70 deutlich sichtbar.",
    },
    sharpenRadius: {
      label: "Schärferadius",
      description: "Klein für feine Details, groß für weiche Filme.",
      help: "Wie breit der Bereich um eine Kante ist, der geschärft wird, in Bildschirmpixeln. Kleine Werte betonen Haare und Stoff. Größere helfen bei unscharfen Filmen, können aber hart wirken.",
    },
    clarity: {
      label: "Klarheit",
      description: "Hebt den Kontrast in Strukturen und Gesichtern.",
      help: "Wirkt auf größere Formen als „Schärfen“, etwa Gesichter, Wolken und Wände, und gibt ihnen mehr Tiefe. Hohe Werte können unnatürlich aussehen, 10 bis 25 ist ein guter Anfang.",
    },
    grain: {
      label: "Stärke",
      description: "Bewegtes Filmkorn. Überdeckt Glättung und Streifen.",
      help: "Feines, bewegtes Korn lässt ein geglättetes Bild natürlicher wirken und verdeckt übrige Blöcke und Streifen. Das ist Geschmackssache: 15 bis 20 ist dezent, 35 deutlich sichtbar.",
    },
    grainSize: {
      label: "Größe",
      description: "Größe eines einzelnen Korns.",
      help: "Kleines Korn wirkt wie moderner Film, großes wie alter Schmalfilm. Gemessen in Bildschirmpixeln.",
    },
    grainColor: {
      label: "Farbigkeit",
      description: "0 ist einfarbig, 100 ganz bunt.",
      help: "Bei 0 verändert das Korn nur die Helligkeit, wie bei Schwarz-Weiß-Film. Höhere Werte fügen farbige Punkte hinzu, wie bei einer Kamera in wenig Licht.",
    },
    grainShadows: {
      label: "Schattenbetonung",
      description: "Verlagert das Korn vom ganzen Bild in die Schatten.",
      help: "Bei 0 ist das Korn gleichmäßig verteilt. Bei 100 ist es in dunklen Bereichen am stärksten und in hellen kaum zu sehen.",
    },
    brightness: {
      label: "Helligkeit",
      description: "Verschiebt die gesamte Helligkeit.",
      help: "Macht das ganze Bild heller oder dunkler. Bei starker Anhebung wird Schwarz grau. Wenn du nur dunkle Szenen besser sehen willst, nimm „Gamma“.",
    },
    contrast: {
      label: "Kontrast",
      description: "Spreizt oder staucht die Tonwerte.",
      help: "Positive Werte machen Helles heller und Dunkles dunkler. Sehr hohe Werte verlieren an beiden Enden Details.",
    },
    saturation: {
      label: "Sättigung",
      description: "Kraft der Farben.",
      help: "0 ist das Original, -100 ist Schwarz-Weiß. Hohe Werte lassen Haut orange aussehen.",
    },
    gamma: {
      label: "Gamma",
      description: "Über 1 hellt mittlere Töne auf.",
      help: "1 ist das Original. Höhere Werte hellen dunkle Szenen auf, während Schwarz und Weiß bleiben, wie sie sind. Gut für dunkle Filme in einem hellen Raum.",
    },
    temperature: {
      label: "Farbtemperatur",
      description: "Negativ ist kühler, positiv wärmer.",
      help: "Negative Werte verschieben das Bild ins Blaue, positive ins Orange. Nützlich, wenn dein Bildschirm einen Farbstich hat.",
    },
    vignette: {
      label: "Vignette",
      description: "Dunkelt die Ecken ab.",
      help: "Dunkelt das Bild zu den Ecken hin ab und lenkt den Blick in die Mitte. Ein reiner Stileffekt.",
    },
  },
  options: {
    fit: {
      fit: { label: "Einpassen", help: "Zeigt das ganze Bild. Schwarze Balken füllen den Rest des Bildschirms." },
      fill: { label: "Füllen", help: "Füllt den Bildschirm ohne Verzerrung. Ränder, die nicht passen, werden abgeschnitten." },
      stretch: { label: "Strecken", help: "Füllt den Bildschirm mit dem ganzen Bild. Gesichter wirken zu breit oder zu schmal." },
    },
    aspect: {
      "file": { label: "Wie in der Datei", help: "Die Form, die in der Datei steht. Richtig für fast jeden Film." },
      "4:3": { label: "4:3", help: "Altes Fernsehen und frühes Kino." },
      "5:4": { label: "5:4", help: "Fast quadratisch, von alten Computerbildschirmen." },
      "16:9": { label: "16:9", help: "Fernsehen und die meisten Serien von heute." },
      "1.85:1": { label: "1,85:1", help: "Kinoformat, etwas breiter als 16:9." },
      "2.39:1": { label: "2,39:1", help: "Sehr breites Kinoformat." },
    },
    engine: {
      native: { label: "Treiber", help: "Dein Grafiktreiber zeigt das Bild. maggi-stream wendet nur das Bildformat an, der Treiber kann selbst hochskalieren, etwa mit RTX Video. Braucht am wenigsten Leistung." },
      custom: { label: "Eigene", help: "maggi-stream verbessert jedes Bild live auf deiner Grafikkarte, mit allen Einstellungen darunter. Braucht mehr Leistung." },
    },
    targetResolution: {
      "auto": { label: "Automatisch", help: "Genau die Größe auf deinem Bildschirm. Für die meisten die beste Wahl." },
      "1080p": { label: "1080p", help: "1920 × 1080. Braucht am wenigsten Leistung. Auf größeren Bildschirmen weicher." },
      "1440p": { label: "1440p", help: "2560 × 1440. Braucht fast doppelt so viel Grafikleistung wie 1080p." },
      "4k": { label: "4K", help: "3840 × 2160. Braucht etwa viermal so viel Grafikleistung wie 1080p. Auf einem kleineren Bildschirm glättet es nur Kanten." },
    },
    upscaler: {
      bilinear: { label: "Bilinear", help: "Mischt einfach benachbarte Pixel. Am schnellsten und am weichsten." },
      lanczos: { label: "Lanczos", help: "Bewährtes Verfahren für alles. Neutral und sauber." },
      fsr: { label: "Kantenadaptiv", help: "Folgt den Kanten, dadurch wirken Linien schärfer als bei Lanczos. Gut für die meisten Filme." },
      ai: { label: "Kantengerichtet", help: "Erkennt die Richtung jeder Linie und zeichnet sie nach. Am schärfsten, ideal für Anime und Zeichnungen, braucht am meisten Leistung. Kein neuronales Netz." },
    },
  },
  presets: {
    original: { name: "Original", description: "Die Datei, wie sie ist." },
    rtx: { name: "RTX", description: "Überlässt das Hochskalieren dem NVIDIA-Treiber." },
    balanced: { name: "Ausgewogen", description: "Leichtes Bereinigen und Schärfen für die meisten Filme." },
    sharp: { name: "Scharf", description: "Mit Supersampling und deutlich schärfer." },
    extreme: { name: "Extrem", description: "Maximale Schärfe mit etwas Filmkorn." },
    rescue: { name: "Rettung", description: "Für stark komprimierte Filme mit Vierecken." },
    film: { name: "Film", description: "Sanft bereinigt, mit sichtbarem Korn." },
    anime: { name: "Anime", description: "Klare Linien und ruhige Flächen ohne Streifen." },
  },
};
