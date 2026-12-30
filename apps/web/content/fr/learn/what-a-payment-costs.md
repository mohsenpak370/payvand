---
title: Ce que coûte un paiement, et pourquoi
description: Où va l’argent quand quelqu’un paie avec Payvand — les frais de réseau, les frais du protocole, le reçu permanent sur la chaîne et les coûts qui font tourner le service.
category: payvand
order: 3
publishedAt: 2026-11-22
updatedAt: 2026-11-24
---

Rien de tout cela n’est gratuit à exploiter, et presque rien de ce que coûte un paiement n’est du
bénéfice. Cette page expose chaque coût et qui le paie, pour que le chiffre à l’écran ne surprenne
jamais.

## Ce que paie le client

Exactement le prix du code, plus les frais de réseau Solana pour la transaction — des fractions de
centime, versés au réseau lui-même, pas à nous. Aucune majoration, aucun frais de service, aucun frais
de traitement. Si un code indique 4 EURC, le portefeuille affiche 4 EURC.

## Ce que paie le vendeur

Deux choses, toutes deux déduites du montant plutôt qu’ajoutées, et toutes deux visibles avant qu’un
code soit partagé :

1. **Les frais du protocole**, un pourcentage du prix. Le taux dépend du montant du prix et
   s’applique au prix entier : 1 % du prix entier jusqu’à 0,1 SOL (ou 10 USDC / EURC), les mêmes
   frais (0,001 SOL ou 0,1 USDC / EURC) sont conservés du seuil jusqu’au double (0,2 SOL ou 20 USDC /
   EURC), puis 0,5 % du prix entier au-delà. Le seuil diffère entre SOL et stablecoins, parce que ce
   n’est pas la même monnaie. Un plafond s’y ajoute : un paiement ne paie
   jamais plus de 0,1 SOL, 10 USDC ou 10 EURC de frais, si bien qu’une très grosse facture paie des
   frais en forme de taux, et non une part d’elle-même qui ne cesse de grandir.
2. **Les frais de reçu**, pour les paiements en token. Chaque paiement réglé laisse un petit reçu
   permanent sur la chaîne. L’espace sur la chaîne se paie d’avance, en SOL, et ne se récupère jamais.
   Les frais de reçu couvrent ce coût, et ils sont calculés au cours du SOL en direct : ils suivent
   donc ce que l’espace coûte aujourd’hui, et non ce que valait le SOL quand la règle a été écrite. Ils
   achètent une quantité fixe d’espace, donc plus lourds sur une petite facture. Une facture en SOL ne
   les porte pas séparément, le vendeur cédant déjà ce loyer sur le prix.

Quand un paiement est assez petit pour que le pourcentage tombe sous le loyer du reçu et les frais de
réseau, le pourcentage n’est pas prélevé du tout : le vendeur paie ces coûts et rien d’autre. Le
protocole ne prend pas de frais sur un tel paiement plutôt que des frais qui ne couvriraient pas leur
propre reçu. Un prix qui ne couvre pas ces coûts est refusé.

L’écran du vendeur montre le montant exact qu’il recevra et la décomposition des frais en ces deux
parties, avant qu’un client voie le code.

## Ce que son exploitation nous coûte

Un paiement va de portefeuille à portefeuille. Nous ne détenons jamais l’argent : aucun encours à
faire fructifier. En revanche, il y a une facture :

- **Des serveurs** : le site et l’API qui construit les codes, lit l’état des paiements et sert les
  boutiques.
- **Une base de données** : comptes, boutiques, produits, codes enregistrés et abonnements.
- **L’accès au réseau** : le service RPC d’où l’app lit les soldes et les états de paiement, une
  infrastructure payante à tout volume réel.
- **L’information de prix** : les taux de change, pour qu’un prix en euros se paie en SOL ou en
  dollars à un taux juste.
- **L’e-mail** : les quelques messages dont un compte a besoin — avis de connexion, réinitialisation.
- **Supervision, sauvegardes et travail de sécurité** : la moitié moins brillante de tout service qui
  touche à l’argent.
- **Des personnes** : construire, réparer, répondre.

L’abonnement boutiques et les frais du protocole en couvrent une partie. Les frais ne sont pas fixés
pour maximiser ce que nous prenons, mais pour garder le service en vie alors qu’un paiement reste moins
cher qu’un terminal de carte.

## Pourquoi les frais ont deux parties

Un pourcentage seul ne couvre pas un coût fixe. Le reçu sur la chaîne coûte pareil pour un paiement
d’une unité ou de mille : des frais uniquement proportionnels seraient trop faibles sur les petits
paiements et une part inutilement forte sur les gros. Les scinder — un pourcentage pour le travail, des
frais fixes pour l’espace, et le reçu comme plancher des deux — garde les petits paiements possibles et
les gros bon marché.

## Ce qui peut changer

Les taux et les frais de reçu sont fixés par la plateforme et suivent le coût d’exploitation ; les
frais de reçu sont recalculés au cours du SOL en direct, pour suivre une hausse du SOL plutôt que
l’absorber. Le prix
d’un code ne change jamais, mais les frais sont ceux en vigueur au moment du paiement : un changement
de taux s’applique donc aussi aux codes déjà partagés et pas encore payés. L’app montre la décomposition
aux taux en vigueur.

## Ce qui a changé

L'acheteur paie exactement le prix affiché sur le code — rien de plus. Les frais de réseau Solana et les
deux petits loyers nécessaires pour écrire le paiement et son reçu sur la chaîne sont déjà compris dans
ce prix : le relais de Payvand les avance et la même transaction les lui rend sur le montant payé. Même
un portefeuille sans aucun SOL peut payer.

Le plancher de la commission du vendeur est « le loyer du reçu plus les frais de réseau » : si le
pourcentage est inférieur à ces coûts, le vendeur ne paie que les coûts et le protocole ne prend rien.
Les frais de réseau se comptent par signature : un règlement envoyé par le relais en porte deux (celle de
l'acheteur et la sienne), un règlement autofinancé une seule ; le prix est facturé pour exactement ce
nombre de signatures, et le remboursement à celui qui les a avancées est le même montant.
