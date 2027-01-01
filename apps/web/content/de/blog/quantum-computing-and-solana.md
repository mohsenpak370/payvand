---
title: "Quantencomputer und Solana: die Gefahr und der Plan"
description: Was Quantencomputer sind, warum sie für Blockchains wie Solana wichtig sind und wie Solana Vermögen und Konsens schützen will.
publishedAt: 2027-01-01
updatedAt: 2027-01-01
---

Eine Zahlung auf Solana ist sicher, weil niemand eine Signatur fälschen kann. Eine
Signatur entsteht mit einem privaten Schlüssel, und sie beweist, dass der Eigentümer
die Zahlung bestätigt hat. Diese Sicherheit beruht auf Mathematik, die normale
Computer nicht lösen können. Ein ausreichend großer Quantencomputer könnte einen
Teil dieser Mathematik lösen. Das nennt man die Quanten-Gefahr, und die
Kernteams von Solana und viele Teams im Ökosystem arbeiten an einer Antwort.

Dieser Beitrag erklärt, was ein Quantencomputer ist, wie er eine Blockchain
beeinflussen könnte und was Solana dagegen tut. Er ist in klaren Worten
geschrieben. Du musst kein Kryptograf sein, um ihm zu folgen.

## Was ist ein Quantencomputer?

Ein normaler Computer speichert Informationen in Bits. Jedes Bit ist entweder 0
oder 1. Ein Quantencomputer arbeitet mit **Qubits**. Ein Qubit kann zugleich 0
und 1 sein, und viele Qubits können auf Arten zusammenwirken, die normale Bits
nicht können.

Das macht einen Quantencomputer nicht bei allem schneller. Er ist sehr gut bei
wenigen besonderen Aufgaben. Eine davon ist, die Faktoren einer großen Zahl zu
finden. Eine andere ist, ein verborgenes Muster in sehr vielen Daten zu finden.
Manche Verschlüsselungen bauen darauf, dass diese Aufgaben für normale Computer
zu schwer sind. Ein großer Quantencomputer würde sie leicht machen.

Eine solche Maschine ist heute nicht bekannt. Die Maschinen, die es gibt, sind
klein und voller Fehler. Fachleute sind sich nicht einig, wann eine wirklich
gefährliche kommt. Die meisten sind sich einig, dass man sich vorher
vorbereiten sollte, weil der Wechsel zu neuer Kryptografie Jahre dauert.

## Warum Blockchains betroffen sind

Ein Krypto-Wallet hält keine Münzen. Es hält Schlüssel. Wenn du Geld sendest,
signiert dein Wallet die Transaktion mit deinem privaten Schlüssel, und das
Netzwerk prüft die Signatur mit deinem öffentlichen Schlüssel. Wer deinen
privaten Schlüssel aus dem öffentlichen Schlüssel ableiten kann, kann Zahlungen
in deinem Namen signieren.

Solana nutzt heute zwei Signaturverfahren:

- **Ed25519** schützt dein Vermögen und jede Transaktion, die du sendest. Es ist
  ein Verfahren auf Basis elliptischer Kurven.
- **BLS12-381** ist eine elliptische Kurve, die Validatoren hilft, sich über die
  Reihenfolge von Blöcken zu einigen und Konsensnachrichten klein zu halten.

Beide beruhen auf elliptischen Kurven, und beide sind die Art von Mathematik, die
ein großer Quantencomputer brechen könnte. Der öffentliche Schlüssel ist im
Netzwerk sichtbar, deshalb könnte ein Angreifer öffentliche Schlüssel heute
sammeln und später zu brechen versuchen. Das wird manchmal „heute sammeln,
später entschlüsseln“ genannt.

## Ist das Geld auf Solana heute gefährdet?

Nein. Im Januar 2027 ist Vermögen auf Solana sicher gegen bekannte Angriffe. Es
ist kein Quantencomputer bekannt, der Ed25519 oder BLS12-381 brechen kann. Die
Pläne unten sind Vorbereitung auf eine mögliche Gefahr in der Zukunft, keine
Antwort auf einen Bruch, der schon passiert ist.

Trotzdem kann die Arbeit nicht warten. Wallets, Börsen, Validatoren und Apps
brauchen Zeit für den Wechsel. Die Kernteams von Solana haben öffentliche Ziele
gesetzt, damit das ganze Ökosystem gemeinsam vorangeht.

## Wie Solana Vermögen schützen will

Das Ziel ist, dass jeder Halter sein Geld bis zum **31. März 2027** mit
Post-Quanten-Kryptografie schützen kann. Der Plan hat mehrere Teile.

### Wiederherstellungsschlüssel in einem neuen nativen Programm

Ein neues natives Programm soll es Nutzern erlauben, **Ersatzschlüssel** unter
mehreren Post-Quanten-Signaturverfahren zu registrieren. Erweist sich ein
Verfahren als schwach, kann das Netzwerk es nicht mehr annehmen und auf einen
Schlüssel umsteigen, den der Nutzer noch besitzt. Der Nutzer verliert sein Geld
beim Wechsel nicht.

Das Programm soll diese NIST-Post-Quanten-Verfahren unterstützen:

- **Falcon-512 (FN-DSA)** — auf Gitter-Mathematik basiert. Kleine Signatur und
  kleiner öffentlicher Schlüssel.
- **Dilithium2 (ML-DSA-44)** — ebenfalls auf Gitter-Mathematik basiert. Weit
  standardisiert und gut untersucht.
- **SLH-DSA-128s (FIPS 205)** — auf Hash-Funktionen basiert. Sehr kleiner
  öffentlicher Schlüssel und große Signatur.

Das Programm ist für das erste Quartal 2027 geplant, mit dem Ziel, den Schutz am
31. März 2027 im Mainnet zu haben.

### Ein Nachweis, der nach einem Kurvenbruch funktioniert

Die meisten Wallets erzeugen Schlüssel aus einer Seed-Phrase. Anza hat
**Ed25519-PoKoS** gebaut: einen Zero-Knowledge-Nachweis, der zeigt, dass du einen
Ed25519-Schlüssel besitzt, ohne den Schlüssel oder sein Geheimnis zu verraten. Er
funktioniert auch dann noch, wenn die Kurve gebrochen ist. So können Wallets mit
Seed-Phrase in einer Post-Quanten-Zukunft das Eigentum an ihren Konten beweisen.
Für Schlüssel, die ohne Seed-Phrase importiert wurden, wird später ein eigener
Weg veröffentlicht.

### Platz für größere Signaturen

Post-Quanten-Signaturen sind größer als die Signaturen von heute. Solanas
Format **Transaction v1** ist im September 2026 gestartet. Es erhöhte die maximale
Transaktionsgröße von 1.232 Byte auf 4.096 Byte und gibt den größeren Signaturen
Platz.

### Geringere Kosten für Post-Quanten-Prüfungen

Programme auf der Chain, die Post-Quanten-Signaturen prüfen, brauchen mehr
Rechenarbeit. **SIMD-0579** fügt einen Keccak-p1600-Systemaufruf hinzu, der die
Kosten dieser Prüfungen etwa halbiert. Er ist für das erste Quartal 2027 geplant.

### Eine Arbeitsgruppe für das ganze Ökosystem

Die Solana Foundation hat die **Solana Post-Quantum Working Group** gegründet. Sie
bringt Kernteams, Kryptografen, Wallet-Teams, Infrastruktur-Anbieter und
Institutionen zusammen — Namen wie Anza, Firedancer, Phantom, Solflare, Coinbase,
Kraken, Ledger, Trezor, Circle, Chainlink, Mastercard und Stripe, neben vielen
anderen. Die Gruppe hilft Teams zu verstehen, was sich ändern muss, neuen Code
zu testen und gleichzeitig mit den Kernteams voranzugehen.

## Wie Solana den Konsens schützen will

Konsens ist, wie Validatoren sich darauf einigen, welche Blöcke es gibt und in
welcher Reihenfolge. Solanas aktueller Konsens, Alpenglow, nutzt BLS12-381.

Anza baut **Quantumglow**, ein Upgrade, das diese Signaturen auf elliptischen
Kurven durch ein Hash-basiertes Verfahren namens **Ax** ersetzt. Es gehört zur
gleichen Familie wie das NIST-Standardverfahren XMSS. Eine Signatur passt in ein
Netzwerkpaket und ist im ganzen Netzwerk schnell zu prüfen. Quantumglow soll bis
**Ende 2027** im Mainnet aktiv werden.

## Wichtige Termine

- **8. April 2026:** Anza veröffentlicht Ed25519-PoKoS.
- **30. Juli 2026:** Anza veröffentlicht Quantumglow.
- **15. September 2026:** Transaction v1 startet, mit Platz für größere
  Signaturen.
- **11. Oktober 2026:** Ein Test-Cluster lief mit Post-Quanten-Signaturen bei
  18,5k Transaktionen pro Sekunde.
- **Q1 2027:** Natives Programm für Ersatzschlüssel, Ziel: Schutz von Vermögen
  mit Post-Quanten-Kryptografie im Mainnet bis 31. März 2027.
- **Q1 2027:** SIMD-0579 Keccak-p1600-Systemaufruf.
- **Ende 2027:** Ziel für Quantumglow im Mainnet.

## Was das für dich bedeutet

- **Wenn du Krypto hältst:** Heute ist nichts zu tun. Wenn dein Wallet eine
  Seed-Phrase nutzt, kannst du das Eigentum an deinem Vermögen auch nach einem
  Kurvenbruch noch beweisen. Bewahre deine Wiederherstellungsphrase sicher und
  offline auf und installiere Wallet-Updates, sobald sie kommen.
- **Wenn du entwickelst:** Plane Unterstützung für die Registrierung von
  Ersatzschlüsseln und für Ed25519-PoKoS-Nachweise ein. Transaction v1 erlaubt
  bereits die größeren Nutzdaten, die Post-Quanten-Signaturen brauchen.
- **Wenn du einen Validator betreibst:** Quantumglow ersetzt BLS12-381 durch ein
  Hash-basiertes Verfahren, geplant für Ende 2027.
- **Wenn du eine Börse oder Custodian bist:** Plane die Registrierung von
  Ersatzschlüsseln für die Konten, die du verwaltest.

Wenn du zuerst Wallets und Schlüssel verstehen willst, lies
[was eine Krypto-Wallet ist](/de/learn/what-is-a-crypto-wallet) und
[was passiert, wenn du mit einem Wallet zahlst](/de/learn/paying-with-a-wallet).
Zum Lernen ohne Risiko kannst du mit kostenlosem Testgeld im
[Testmodus](/de/learn/test-money-on-devnet) üben.

## Quellen

- [Solana is going post-quantum](https://solana.com/news/solana-is-going-post-quantum)
- [Announcing Solana's Post-Quantum Working Group](https://solana.com/news/announcing-solanas-post-quantum-working-group)
