import { MORE_SIGNS } from './moreSigns'

const LINES = `
👍|+1 thumbsup|thumbs up, yes, agree, good|Daumen hoch, ja, gut, einverstanden
❤️|heart|red heart, love|rotes Herz, Liebe
😂|joy|tears of joy, laugh|Freudentränen, lachen
🎉|tada party|party popper, celebrate|Konfetti, feiern, Party
👀|eyes|eyes, look, see|Augen, schauen, sehen
✅|white_check_mark check|check mark, done, yes|Haken, erledigt, fertig, ja
🙏|pray thanks|folded hands, thanks, please|gefaltete Hände, danke, bitte
👏|clap|clapping hands, applause, bravo|klatschende Hände, Applaus, bravo
👎|-1 thumbsdown|thumbs down, no, bad|Daumen runter, nein, schlecht
🙌|raised_hands|raised hands, hooray|erhobene Hände, hurra
💯|100|hundred points, full|hundert Punkte, voll
🔥|fire|fire, hot|Feuer, heiß
😀|grinning|grinning face, happy|grinsendes Gesicht, fröhlich
😄|smile|smiling face, happy, laugh|lachendes Gesicht, fröhlich
🙂|slightly_smiling_face|slight smile|leichtes Lächeln
😊|blush|warm smile, blush|warmes Lächeln, erröten
😉|wink|winking face|Zwinkern
😁|grin|beaming face, teeth|strahlendes Gesicht, Zähne
😅|sweat_smile|smile with sweat, relief|Lachen mit Schweiß, erleichtert
🤣|rofl|rolling on the floor, laugh|vor Lachen kugeln
😍|heart_eyes|heart eyes, love|Herzaugen, verliebt
🥰|smiling_face_with_hearts|smile with hearts, love|Lächeln mit Herzen, Liebe
😘|kissing_heart|blowing a kiss|Kuss, Küsschen
😎|sunglasses|sunglasses, cool|Sonnenbrille, cool
🤩|star_struck|star eyes, wow|Sternaugen, wow
🥳|partying_face|partying face, celebrate|feierndes Gesicht, Party
🤗|hugs|hug|Umarmung, umarmen
🤔|thinking_face thinking|thinking face, hmm|nachdenklich, denken, hm
🤨|raised_eyebrow|raised eyebrow, doubt|hochgezogene Augenbraue, Zweifel
😐|neutral_face|neutral face|neutrales Gesicht
🙄|roll_eyes|rolling eyes|Augen rollen
😏|smirk|smirk|schmunzeln
😬|grimacing|grimace, awkward|Grimasse, peinlich
😮|open_mouth|open mouth, surprise, wow|offener Mund, überrascht, staunen
😱|scream|scream, fear, shock|Schrei, Angst, Schock
😳|flushed|flushed face, embarrassed|errötet, verlegen
😢|cry|crying face, sad|weinen, traurig
😭|sob|sobbing, sad|heulen, schluchzen, traurig
😞|disappointed|disappointed face, sad|enttäuscht, traurig
😕|confused|confused face|verwirrt
😡|rage|angry face, rage|wütend, Wut, zornig
😤|triumph|huffing face, steam|schnauben, genervt
😴|sleeping|sleeping face, tired|schlafen, müde
🥱|yawning_face|yawning face, tired|gähnen, müde
🤒|face_with_thermometer sick|sick, ill, fever|krank, Fieber
🤧|sneezing_face|sneezing, cold|niesen, Schnupfen, erkältet
🤯|exploding_head|exploding head, mind blown|explodierender Kopf, unfassbar
🤷|shrug|shrug, no idea|Achselzucken, keine Ahnung
🤦|facepalm|facepalm|Hand vors Gesicht
🤖|robot|robot|Roboter
👻|ghost|ghost|Gespenst, Geist
💀|skull|skull, dead|Totenkopf, tot
💩|poop|pile of poo|Kothaufen, Kacke
👋|wave|waving hand, hello, bye|winkende Hand, hallo, tschüss
👌|ok_hand|ok hand|ok, in Ordnung
✌️|v|victory hand, peace|Victory, Frieden
🤞|crossed_fingers|crossed fingers, luck|Daumen drücken, Glück
🤝|handshake|handshake, deal|Händedruck, abgemacht
💪|muscle|strong arm, muscle|starker Arm, Muskel, Kraft
✋|raised_hand|raised hand, stop, me|erhobene Hand, melden, halt
☝️|point_up|pointing up|Zeigefinger hoch
👉|point_right|pointing right|nach rechts zeigen
👈|point_left|pointing left|nach links zeigen
👇|point_down|pointing down|nach unten zeigen
✍️|writing_hand|writing hand|schreibende Hand, schreiben
🫶|heart_hands|heart hands, love|Herz mit Händen, Liebe
🧡|orange_heart|orange heart|oranges Herz
💛|yellow_heart|yellow heart|gelbes Herz
💚|green_heart|green heart|grünes Herz
💙|blue_heart|blue heart|blaues Herz
💜|purple_heart|purple heart|lila Herz
🖤|black_heart|black heart|schwarzes Herz
💔|broken_heart|broken heart|gebrochenes Herz
✨|sparkles|sparkles, new, clean|Funkeln, neu, glänzen
⭐|star|star|Stern
💥|boom|collision, boom|Knall, Zusammenstoß
⚡|zap|lightning, fast, power|Blitz, schnell, Strom
💡|bulb|light bulb, idea|Glühbirne, Idee
❌|x|cross mark, no, wrong|Kreuz, nein, falsch
❓|question|question mark|Fragezeichen, Frage
❗|exclamation|exclamation mark, important|Ausrufezeichen, wichtig
⚠️|warning|warning, careful|Warnung, Achtung, Vorsicht
⛔|no_entry|no entry, forbidden|Einfahrt verboten, gesperrt
🛑|stop_sign stop|stop sign|Stoppschild, halt
➕|heavy_plus_sign plus|plus, add|plus, hinzufügen
➖|heavy_minus_sign minus|minus, remove|minus, entfernen
🆗|ok|ok button|ok
🆕|new|new button|neu
🔴|red_circle|red circle|roter Kreis
🟡|yellow_circle|yellow circle|gelber Kreis
🟢|green_circle|green circle|grüner Kreis
🔵|blue_circle|blue circle|blauer Kreis
🚀|rocket|rocket, launch, ship|Rakete, Start
🎯|dart|bullseye, target, goal|Zielscheibe, Ziel, Treffer
🏆|trophy|trophy, win|Pokal, gewinnen
🥇|first_place|gold medal, first|Goldmedaille, erster
🎁|gift|gift, present|Geschenk
🎂|birthday|birthday cake|Geburtstagstorte, Geburtstag
🎈|balloon|balloon|Luftballon
📌|pushpin pin|pushpin, pin|Stecknadel, anheften
📎|paperclip|paperclip, attachment|Büroklammer, Anhang
📅|calendar date|calendar, date|Kalender, Termin, Datum
📈|chart_up chart_with_upwards_trend|chart rising, growth|steigendes Diagramm, Wachstum
📉|chart_down chart_with_downwards_trend|chart falling|fallendes Diagramm
📊|bar_chart|bar chart|Balkendiagramm
📝|memo|memo, note, write|Notiz, schreiben
📄|page_facing_up|page, document|Seite, Dokument
📁|file_folder|folder|Ordner
📚|books|books, read|Bücher, lesen
📦|package|package, box|Paket, Karton
📣|mega|megaphone, announce|Megafon, Ankündigung
🔔|bell|bell, notification|Glocke, Benachrichtigung
🔕|no_bell|bell off, mute|Glocke aus, stumm
💬|speech_balloon|speech balloon, talk|Sprechblase, reden
📞|phone telephone_receiver|telephone, call|Telefon, Anruf
📧|email|e-mail|E-Mail
📷|camera|camera, photo|Kamera, Foto
💻|computer|laptop, computer|Laptop, Computer
🐛|bug|bug, fault|Käfer, Raupe, Fehler
🔧|wrench|wrench, repair|Schraubenschlüssel, reparieren
🔨|hammer|hammer, build|Hammer, bauen
🔒|lock|lock, closed|Schloss, gesperrt
🔓|unlock|open lock|offenes Schloss
🔑|key|key|Schlüssel
🔍|mag|magnifying glass, search|Lupe, suchen
🔗|link|link, chain|Verknüpfung, Kette
♻️|recycle|recycle|Recycling, wiederverwenden
🧪|test_tube|test tube, test|Reagenzglas, Test
💰|moneybag|money bag|Geldsack, Geld
⏰|alarm_clock|alarm clock, time|Wecker, Zeit
⏳|hourglass hourglass_flowing_sand|hourglass, wait|Sanduhr, warten
☕|coffee|coffee, break|Kaffee, Pause
🍵|tea|tea|Tee
🍕|pizza|pizza, food|Pizza, Essen
🍔|hamburger|hamburger, food|Hamburger, Essen
🥗|green_salad|salad, food|Salat, Essen
🍎|apple|apple, fruit|Apfel, Obst
🍌|banana|banana, fruit|Banane, Obst
🍪|cookie|cookie|Keks
🍰|cake|cake|Kuchen, Torte
🍫|chocolate_bar|chocolate|Schokolade
🍺|beer|beer|Bier
🍷|wine_glass|wine|Wein
🍾|champagne|champagne, celebrate|Sekt, feiern
🏠|house|house, home|Haus, Zuhause
🏢|office|office building, work|Bürogebäude, Büro, Arbeit
🏖️|beach_umbrella|beach, holiday|Strand, Urlaub
🌴|palm_tree|palm tree, holiday|Palme, Urlaub
🚌|bus|bus|Bus
🚆|train2 train|train|Zug, Bahn
🚗|car|car|Auto
🚲|bike|bicycle|Fahrrad
🏃|runner|running, hurry|laufen, rennen, Eile
✈️|airplane|airplane, travel|Flugzeug, Reise
⛵|sailboat|sailing boat|Segelboot
⚓|anchor|anchor, harbour|Anker, Hafen
☀️|sunny|sun, sunny|Sonne, sonnig
🌞|sun sun_with_face|sun with face|Sonne mit Gesicht
⛅|partly_sunny|cloud with sun|Wolke mit Sonne
🌧️|rain|rain|Regen
❄️|snowflake|snowflake, cold, winter|Schneeflocke, kalt, Winter
🌈|rainbow|rainbow|Regenbogen
🌊|ocean|wave, sea|Welle, Meer
🌙|crescent_moon|moon, night|Mond, Nacht
🌍|earth_africa|globe, world|Erde, Welt
🌱|seedling|seedling, grow|Keimling, wachsen
🌳|deciduous_tree|tree|Baum
🎄|christmas_tree|Christmas tree|Weihnachtsbaum, Weihnachten
🌻|sunflower|sunflower, flower|Sonnenblume, Blume
🌹|rose|rose, flower|Rose, Blume
💐|bouquet|bouquet, flowers|Blumenstrauß, Blumen
🍀|four_leaf_clover|four leaf clover, luck|Kleeblatt, Glück
🐱|cat|cat|Katze
🐶|dog|dog|Hund
🐭|mouse|mouse|Maus
🦊|fox_face|fox|Fuchs
🐻|bear|bear|Bär
🐧|penguin|penguin|Pinguin
🐝|bee honeybee|bee|Biene
🐢|turtle|turtle, slow|Schildkröte, langsam
🐌|snail|snail, slow|Schnecke, langsam
🐟|fish|fish|Fisch
🦄|unicorn|unicorn|Einhorn
⚽|soccer|football|Fußball
🎮|video_game|video game, play|Videospiel, spielen
🎲|game_die|dice, chance|Würfel, Zufall
🎨|art|palette, paint|Palette, malen
🎵|musical_note music|musical note, music|Note, Musik
🎧|headphones|headphones, listen|Kopfhörer, hören
🎬|clapper|clapper board, film|Filmklappe, Film
`

export type Sign = { sign: string; codes: string[]; en: string; de: string }

export const SIGNS: Sign[] = [...LINES.trim().split('\n'), ...MORE_SIGNS].map((line) => {
  const [sign = '', codes = '', en = '', de = ''] = line.split('|')
  return { sign, codes: codes.split(' '), en, de }
})
