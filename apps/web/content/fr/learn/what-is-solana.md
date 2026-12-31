---
title: Qu'est-ce que Solana ?
description: Un des réseaux de paiement publics — conçu pour beaucoup de petits paiements plutôt que pour quelques gros. Ce qu'il fait, ce qu'il coûte, et qui le dirige (personne).
category: solana
order: 1
publishedAt: 2026-11-12
updatedAt: 2026-12-31
---

Solana est un **réseau**, pas une app et pas une entreprise. C'est un ensemble de règles que des
milliers d'ordinateurs indépendants suivent pour être d'accord sur le même registre de qui a payé
qui.

Vous ne « vous connecterez » jamais à Solana, comme vous ne vous connectez pas à Visa. Vous utilisez
un portefeuille ou une app qui lui parle — [Payvand](/fr/learn/monthly-allowance-explained) est une de
ces apps, et [passer sa carte](/fr/learn/paying-with-a-wallet) en est à peu près l'équivalent
quotidien.

## Pour quoi il est conçu

Les réseaux crypto plus anciens étaient conçus pour régler avec soin quelques gros transferts.
Solana a été conçu pour le cas inverse : un très grand nombre de petits paiements, rapidement.

- **Les blocs arrivent en continu**, environ cinq fois par seconde.
- **Les paiements sont traités en parallèle** plutôt qu'un par un, ce qui lui permet de suivre des
  milliers de paiements par seconde.
- **Un paiement est final en bien moins d'une seconde** — environ un septième de seconde en
  général. [Ce chiffre mérite son propre guide](/fr/learn/when-is-a-payment-final), parce que
  « final » est le mot qui compte au comptoir d'un commerce.
- **Les frais sont de 0,000005 SOL**, une fraction de centime, quelle que soit la taille du
  paiement ([pourquoi c'est ainsi](/fr/learn/what-is-a-fee)) ; le reste de ce que coûte un paiement est
  dans [ce que coûte un paiement, et pourquoi](/fr/learn/what-a-payment-costs).

## Qui le tient honnête

Solana utilise la **preuve d'enjeu**. Quelques milliers d'ordinateurs, appelés validateurs,
prennent les tours pour écrire de nouvelles pages dans le registre. Pour prendre un tour, ils
doivent immobiliser un dépôt en SOL. S'ils trichent ou tombent en panne, ils perdent des
récompenses, et ceux qui leur ont délégué des SOL peuvent les déplacer ailleurs. Le dépôt lui-même
n'est pas confisqué aujourd'hui ([les détails](/fr/learn/proof-of-stake-and-validators)).

C'est tout le modèle de sécurité, et il a un effet secondaire agréable : pas de fermes de minage,
pas d'entrepôt de cartes graphiques, pas de compétition brûlant de l'électricité pour deviner un
nombre. Comparé aux réseaux à preuve de travail, faire tourner Solana consomme très peu d'énergie
pour le nombre de paiements qu'il traite.

Personne ne peut l'éteindre, et personne ne peut changer les règles en douce : modifier quoi que
ce soit d'important demande l'accord de ceux qui font tourner les validateurs et des détenteurs
qui leur délèguent leur SOL.

## Ce qu'est le SOL

Le SOL est la monnaie propre au réseau, avec deux rôles :

- **Il paie les frais.** Chaque paiement porte des frais en SOL, y compris les paiements en euros
  ou en dollars.
- **Il sécurise le réseau.** Les validateurs immobilisent du SOL en dépôt, et ceux qui détiennent
  du SOL peuvent le déléguer à un validateur et recevoir une part des récompenses.

Certains achètent et gardent aussi du SOL comme placement, d'où les variations de son prix. Vous
n'avez pas besoin de suivre ce prix pour utiliser le réseau, au-delà de garder un peu de SOL pour
les frais.

## Des dollars et des euros sur Solana

USDC et EURC sont des jetons émis par Circle qui vivent sur Solana et valent un dollar et un euro
chacun. Un commerce peut vous annoncer 4,50 EURC et savoir que c'est ce qu'il recevra une seconde
plus tard — [le guide des stablecoins explique pourquoi cela tient](/fr/learn/stablecoins-explained).

## Un mot honnête sur les pannes

Comme tout réseau fait tourner par de nombreux ordinateurs indépendants, Solana a connu de
mauvais jours : une poignée de fois dans son histoire, la production de blocs s'est arrêtée un
moment et les paiements ont dû attendre. C'est rare, c'est public quand cela arrive, et c'est une
raison pour laquelle les apps montrent un paiement comme *confirmé* au lieu de supposer qu'il a
marché.

## Ce que cela signifie pour vous

Solana est la plomberie qui permet à un paiement au comptoir d'être aussi rapide qu'un passage de
carte et moins cher que des frais de carte, sans entreprise au milieu qui prend sa part. Vous
n'avez pas besoin de comprendre la plomberie pour l'utiliser — mais savoir que personne ne le
possède explique à la fois la liberté et la responsabilité.
