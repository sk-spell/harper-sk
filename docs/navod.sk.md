# Harper so slovenčinou: inštalácia a používanie

Harper je kontrola pravopisu a gramatiky, ktorá beží celá vo vašom počítači a text nikam neposiela. Oficiálny Harper
zatiaľ vie len po anglicky. Tu sú neoficiálne zostavy so slovenčinou, kým slovenčina nebude v oficiálnom Harperi.
Slovník pochádza z projektu sk-spell (hunspell-sk, Zdenko Podobný a ďalší), slovenské pravidlá sú v tomto repozitári.

Slovenský modul kontroluje pravopis a časť gramatiky a typografie (napríklad predložky s/so a z/zo, čiarky pred
vedľajšími vetami, medzery pri jednotkách a percentách, úvodzovky a pomlčky). Každé pravidlo sa dá vypnúť zvlášť.
Rozhranie doplnkov je zatiaľ po anglicky.

## Čo si stiahnuť

Všetko je na stránke [Releases](https://github.com/sk-spell/harper-sk/releases). Vydania sú troch druhov:

- `v…` obsahuje doplnky pre Firefox, Thunderbird a Chrome so slovenčinou v balíku. Tie stačia väčšine ľudí.
- `tools-v…` obsahuje programy `harper-ls` (pre editory) a `harper-cli` (príkazový riadok) pre Linux a Windows.
- `plugin-v…` obsahuje samotný slovenský modul `harper-sk.wasm` pre programy z `tools-v…` a pre KDE.

Pri každom súbore je kontrolný súčet v `SHA256SUMS`.

## Firefox

Potrebujete Firefox 146 alebo novší. Otvorte vo Firefoxe súbor `harper-sk-…-firefox.xpi` zo stránky vydania
a inštaláciu potvrďte. Doplnok je podpísaný, takže ho Firefox prijme bez ďalších nastavení.

Harper kontroluje len stránky, na ktorých to dovolíte. V Správcovi doplnkov (`about:addons`) pri doplnku Harper
otvorte kartu Oprávnenia a povoľte prístup na stránky, kde ho chcete používať.

## Thunderbird

V Thunderbirde otvorte Doplnky a témy, v ponuke ozubeného kolieska zvoľte Nainštalovať doplnok zo súboru a vyberte
`harper-sk-…-thunderbird.xpi`. Potom otvorte novú správu a píšte. Odporúčame Thunderbird 140 alebo novší.

## Chrome a prehliadače na ňom založené

Súbor `harper-sk-…-chrome.zip` rozbaľte do nového prázdneho priečinka (súbory sú v archíve priamo, bez priečinka).
Otvorte `chrome://extensions`, zapnite Režim pre vývojárov, kliknite na Načítať rozbalené a vyberte ten priečinok.
Chrome bude pri každom spustení upozorňovať na rozšírenie v režime pre vývojárov. Priečinok nemažte, Chrome
rozšírenie načítava z neho.

## Jazyk a prepínanie

Nová inštalácia začína po slovensky a odznak pri textovom poli ukazuje SK. Ďalší jazyk pridáte v nastaveniach
doplnku (tlačidlo Harper na lište, Settings, časť Languages). Medzi vybranými jazykmi prepínate v textovom poli
klávesmi Ctrl+Shift+Space. Prvé prepnutie môže trvať niekoľko sekúnd, kým sa slovník načíta.

## Aktualizácia

Firefox a Thunderbird: nainštalujte nový `.xpi` rovnako ako prvý. Nastavenia aj vaše slová ostanú.

Chrome: nový `.zip` rozbaľte do toho istého priečinka a na `chrome://extensions` kliknite pri doplnku Harper na
tlačidlo opätovného načítania. Bez neho Chrome ďalej používa starú verziu.

Ak prechádzate z verzie staršej ako v3.4.0-sk.1, otvorte raz nastavenia, vyberte slovenčinu a v pravidlách kliknite
na Reset to Defaults. Staršie verzie si uložili hodnotu každého pravidla, takže zmenené predvolby by sa inak
neprejavili. Vaše vlastné slová ostanú, ručne zapnuté alebo vypnuté pravidlá sa vrátia na predvolené.

## Editory a príkazový riadok (harper-ls, harper-cli)

Programy z vydania `tools-v…` nemajú v sebe žiadny jazyk okrem angličtiny. Slovenčinu doplníte modulom:

    tar xzf harper-cli-…-x86_64-unknown-linux-gnu.tar.gz
    tar xzf harper-ls-…-x86_64-unknown-linux-gnu.tar.gz
    install -m 755 harper-cli harper-ls ~/.local/bin/
    harper-cli plugin install harper-sk.wasm
    harper-cli plugin list

Posledný príkaz má vypísať `sk Slovenčina (harper-sk.wasm)` s verziou modulu. Kontrola súboru:
`harper-cli lint --language sk text.txt`.

`harper-ls` rozpozná jazyk dokumentu sám, keď má dokument aspoň desať slov. Kratšie texty kontroluje v jazyku
z nastavenia `fallbackLanguage` (predvolene angličtina), preto ho nastavte na `sk`.

### Kate

V Kate otvorte Nastavenia, Nastaviť Kate…, LSP klient, kartu Nastavenia servera používateľa a vložte nastavenie
podľa verzie Kate. Verziu nájdete v ponuke Pomocník, O aplikácii Kate.

Kate 26.12 a novšia:

    {
      "servers": {
        "plaintext": {
          "highlightingModeRegex": "^Normal$",
          "servers": {
            "harper-ls": {
              "command": ["harper-ls", "--stdio"],
              "priority": 1,
              "settings": { "harper-ls": { "language": "auto", "fallbackLanguage": "sk" } }
            }
          }
        },
        "markdown": {
          "highlightingModeRegex": "^Markdown$",
          "servers": {
            "harper-ls": {
              "command": ["harper-ls", "--stdio"],
              "priority": 1,
              "settings": { "harper-ls": { "language": "auto", "fallbackLanguage": "sk" } }
            }
          }
        }
      }
    }

Kate použije pre jazyk jediný server: skúša ich od najvyššej hodnoty `priority` a zostane pri prvom, ktorý sa
spustí. `"priority": 1` zaručí, že pri Markdowne má `harper-ls` prednosť pred predvoleným serverom Kate. Hlásenie
„Found old LSP config format for language…“ znamená, že Kate 26.12 dostala nastavenie v staršom formáte nižšie
a server nespustí.

Kate 26.08 a staršia:

    {
      "servers": {
        "plaintext": {
          "command": ["harper-ls", "--stdio"],
          "highlightingModeRegex": "^Normal$",
          "settings": { "harper-ls": { "language": "auto", "fallbackLanguage": "sk" } }
        },
        "markdown": {
          "command": ["harper-ls", "--stdio"],
          "highlightingModeRegex": "^Markdown$",
          "settings": { "harper-ls": { "language": "auto", "fallbackLanguage": "sk" } }
        }
      }
    }

Pri prvom otvorení dokumentu sa Kate spýta, či smie `harper-ls` spustiť. Ak používate aj Harper cez Sonnet (nižšie),
vypnite v `harper-ls` pravopis, aby nebol hlásený dvakrát: do `"harper-ls"` pridajte
`"linters": { "SlovakSpellCheck": false, "SpellCheck": false }`.

## KDE (KWrite, Kate, KMail a ďalšie aplikácie so Sonnetom)

Pre aplikácie KDE je samostatný zásuvný modul pre Sonnet [harper-sonnet](https://github.com/braklo/harper-sonnet). Zatiaľ nemá hotové
balíky, zostavuje sa zo zdrojov podľa jeho README (Rust, CMake, Qt 6 a KDE Frameworks 6). Kontroluje len pravopis
po slovách, gramatiku nie. Modul `harper-sk.wasm` z najnovšieho vydania `plugin-v…` patrí do `~/.config/harper/plugins/`,
rovnako ako pre `harper-ls`. Po inštalácii sa odhláste a znova prihláste. Prvé slovo po inštalácii modulu trvá
niekoľko sekúnd, kým sa modul pripraví, potom je kontrola okamžitá. Po každej aktualizácii KDE Frameworks spustite
`harper-sonnet-check`: keď sa Sonnet zmení, zásuvný modul sa prestane načítať a treba ho zostaviť znova.

## Kde sú vaše slová

Doplnky si slová ukladajú v prehliadači, každý zvlášť. `harper-ls`, `harper-cli` a zásuvný modul pre Sonnet zdieľajú
súbory v `~/.config/harper-ls/` (`dictionary.txt` pre angličtinu, `dictionary-sk.txt` pre slovenčinu).

## Odinštalovanie

Doplnky odstránite v správcovi doplnkov prehliadača alebo Thunderbirdu. Programy zmažte z `~/.local/bin`, modul
príkazom `harper-cli plugin remove sk` alebo zmazaním `~/.config/harper/plugins/harper-sk.wasm`.

## Čo nie je chyba

Podčiarknutie niekedy nesiaha až na koniec posledného písmena. Pri „ť“, „ľ“ a „ď“ trčí za čiaru mäkčeň, pred čiarkou
a bodkou najmä „r“. Čiara sa kreslí podľa šírky, ktorú slovu určuje písmo, a kresba niektorých písmen ju trochu
presahuje. Slovo je označené správne a pri oprave sa nahradí celé, takže to netreba hlásiť.

## Chyby a návrhy

Chýbajúce alebo zle skloňované slovo patrí do [hunspell-sk](https://github.com/sk-spell/hunspell-sk/issues), lebo tam
je slovník. Všetko ostatné (zlé hlásenie, pravidlo, doplnok, inštalácia) hláste v
[harper-sk](https://github.com/sk-spell/harper-sk/issues). Píšte po slovensky alebo po anglicky.
