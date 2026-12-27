---
title: Pourquoi chaque paiement coûte une fraction de centime
description: Qui reçoit les frais, pourquoi le prix affiché est le coût complet, et pourquoi un paiement échoué coûte quand même quelque chose.
category: basics
order: 6
publishedAt: 2026-11-12
updatedAt: 2026-11-25
---

Chaque paiement est une nouvelle ligne écrite dans le carnet partagé, et l'écrire demande à un
ordinateur un vrai travail. Les **frais** sont ce qui paie ce travail.

Sur Solana, les frais de base sont de **5 000 lamports**, soit 0,000005 SOL — une fraction de
centime. Ils sont prélevés par signature : un paiement simple, c'est des frais.

## La comparaison avec une carte

Avec une carte, le commerce paie environ 1 à 3 % de chaque vente au réseau de cartes, plus une
location mensuelle pour le terminal. Sur un paiement de 4,50, cela fait quelques centimes qui
disparaissent du côté du commerce — et c'est pourquoi les petits commerces refusent parfois les
cartes en dessous d'un montant minimum.

Les frais crypto sont différents sur deux points :

- **Ils sont fixes.** Payer 2 ou payer 2 000 coûte la même somme minuscule, parce que le travail
  est le même.
- **C'est le vendeur qui les paie, sur le prix.** Aucune location de terminal, aucun abonnement pour encaisser un paiement, rien ajouté au-dessus : l'acheteur paie exactement le prix affiché, et les frais de réseau
  comme le loyer du reçu sortent de la part du vendeur.

## Pourquoi aucun SOL n'est nécessaire, même pour payer en USDC

Les frais sont toujours payés dans la monnaie propre au réseau, le SOL. Voyez cela comme le
timbre : la lettre peut contenir des billets, mais le timbre doit être celui de la poste.

Ce n'est pas pour autant à vous d'acheter ce timbre. Le relais de Payvand paie les frais de réseau et
avance les petits loyers du paiement et de son reçu sur la chaîne, et la même transaction les lui rend
sur le prix. Un portefeuille rempli d'USDC et sans aucun SOL peut donc payer, et son solde baisse
exactement du prix.

Les frais se comptent par signature : un règlement en porte une quand le portefeuille paie lui-même et
deux quand un relais le soumet. Le prix est facturé pour exactement ce nombre de signatures, si bien
qu'un relais ne garde jamais plus qu'il n'a dépensé. C'est seulement si aucun relais ne prend le
paiement que le portefeuille avance ces coûts, et la même transaction les lui rend.

## Quand le réseau est chargé

Solana autorise aussi des **frais de priorité** facultatifs — un petit pourboire pour être inclus
plus vite, un peu comme payer un supplément pour un envoi express. La plupart du temps ils sont
inutiles, et Payvand n'en ajoute pas aux paiements ordinaires.

## Pourquoi un paiement échoué coûte quand même quelque chose

Si une transaction atteint le réseau et échoue, les changements sont annulés mais les frais sont
toujours prélevés, parce que le travail a déjà été fait. La somme est minuscule, mais c'est une
raison de ne pas marteler un bouton qui échoue sans arrêt — réglez d'abord la cause.

## Un autre petit coût : le dépôt de compte

Créer un nouveau compte sur le réseau demande un petit dépôt en SOL, immobilisé tant que le compte
existe. Il est **remboursable** : fermer le compte le rend. La cagnotte mensuelle de Payvand le fait
une fois, et c'est en partie pourquoi ouvrir une autorisation coûte un peu plus que la limite
elle-même.

## Ce que cela signifie pour vous

Les frais ne sont ni à craindre ni à budgéter. Le prix affiché est le coût complet : les frais de
réseau et le loyer du reçu y sont déjà compris, et ils restent si petits qu'il est plus facile de les
ignorer que de les calculer.

Les frais de réseau ne sont que la plus petite part de ce que coûte un paiement. Où va le reste — la part du protocole, le reçu permanent sur la chaîne et les coûts qui font tourner le service — est décrit dans [ce que coûte un paiement](/fr/learn/what-a-payment-costs).
