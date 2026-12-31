---
title: Blocs, slots et époques
description: Solana découpe le temps en slots et en époques.
chapter: 4
order: 1
emoji: ⏱️
words:
  - term: Slot
    meaning: Un court moment où un validateur peut faire un bloc.
  - term: Époque
    meaning: Un groupe plus long de slots, environ un jour.
questions:
  - id: blocks-slots-and-epochs-q1
    prompt: Qu'est-ce qu'un slot ?
    choices:
      - Un jour de la semaine
      - Un court moment où un validateur peut faire un bloc
      - Une sorte de pièce
  - id: blocks-slots-and-epochs-q2
    prompt: Qu'est-ce qu'une époque ?
    choices:
      - Un groupe plus long de slots, environ un jour
      - Un seul paiement
      - Une clé secrète
  - id: blocks-slots-and-epochs-q3
    prompt: Pourquoi les époques existent-elles ?
    choices:
      - Pour ralentir les paiements
      - Pour imprimer de nouvelles pièces
      - Pour regrouper le temps du staking et des récompenses
---

Solana mesure le temps en petits morceaux. Un **slot** est un court moment où un validateur peut faire un bloc. Les blocs gardent les transactions.

Beaucoup de slots forment une **époque**. Sur devnet, une époque dure un peu plus d'un jour. Les changements de staking, les récompenses et les tours des validateurs arrivent aux limites d'époque.
