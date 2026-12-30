// @vitest-environment happy-dom
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, defineComponent, h } from 'vue'
import type { ProgressBadge, ProgressResponse } from '~/composables/useProfileProgress'
import ProfileProgressCard from './ProfileProgressCard.vue'

function translate(key: string, params?: Record<string, unknown>) {
  if (!params) return key
  return `${key}:${Object.values(params).join('/')}`
}

const UCardStub = defineComponent({
  name: 'UCard',
  setup(_, { slots }) {
    return () => h('div', { 'data-card': '' }, [slots.header?.(), slots.default?.()])
  }
})

interface AlertAction {
  label: string
  onClick?: () => void
}

const UAlertStub = defineComponent({
  name: 'UAlert',
  props: {
    title: { type: String, default: '' },
    description: { type: String, default: '' },
    actions: { type: Array as () => AlertAction[], default: () => [] }
  },
  setup(props) {
    return () => h('div', { 'data-alert': '' }, [
      props.title,
      props.description,
      ...props.actions.map(action => h('button', {
        type: 'button',
        onClick: action.onClick
      }, action.label))
    ])
  }
})

const UIconStub = defineComponent({
  name: 'UIcon',
  props: { name: { type: String, default: '' } },
  setup(props) {
    return () => h('span', { 'data-icon': props.name })
  }
})

const UBadgeStub = defineComponent({
  name: 'UBadge',
  props: {
    label: { type: String, default: '' },
    color: { type: String, default: '' }
  },
  setup(props) {
    return () => h('span', { 'data-badge': props.color }, props.label)
  }
})

const UButtonStub = defineComponent({
  name: 'UButton',
  props: { label: { type: String, default: '' } },
  setup(props, { attrs }) {
    return () => h('button', { ...attrs, type: 'button' }, props.label)
  }
})

const UModalStub = defineComponent({
  name: 'UModal',
  props: {
    open: { type: Boolean, default: false },
    title: { type: String, default: '' },
    description: { type: String, default: '' }
  },
  setup(props, { slots }) {
    return () => props.open
      ? h('div', { 'data-modal': '' }, [
          h('h2', props.title),
          h('p', props.description),
          slots.body?.(),
          slots.footer?.()
        ])
      : null
  }
})

const BadgeNftClaimStub = defineComponent({
  name: 'BadgeNftClaim',
  props: { badge: { type: String, default: '' } },
  setup: props => () => h('div', { 'data-nft': props.badge })
})

function badge(key: string, target = 1, earned = false, progress = 0, awardedAt: number | null = null): ProgressBadge {
  return { key, earned, awarded_at: awardedAt, progress, target }
}

const NEW_ACCOUNT: ProgressResponse = {
  xp: 0,
  level: {
    number: 1,
    key: 'newcomer',
    min_xp: 0,
    next: { number: 2, key: 'starter', min_xp: 50 }
  },
  badges: [
    badge('wallet_ready'),
    badge('open_for_business'),
    badge('menu_ready'),
    badge('code_maker'),
    badge('first_payment'),
    badge('regular_payer', 10),
    badge('hundred_payer', 100),
    badge('thousand_payer', 1000),
    badge('first_sale'),
    badge('busy_counter', 10),
    badge('refund_given'),
    badge('early_adopter')
  ]
}

function mountCard(props: {
  progress: ProgressResponse | null
  loading: boolean
  failure: string
}) {
  return mount(ProfileProgressCard, {
    props,
    global: {
      stubs: {
        UCard: UCardStub,
        UAlert: UAlertStub,
        UIcon: UIconStub,
        UBadge: UBadgeStub,
        UButton: UButtonStub,
        UModal: UModalStub,
        BadgeNftClaim: BadgeNftClaimStub
      },
      mocks: { $t: translate }
    }
  })
}

beforeEach(() => {
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('useI18n', () => ({ t: translate }))
  vi.stubGlobal('formatDate', () => 'date')
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('ProfileProgressCard', () => {
  it('shows a quiet loading state before the first answer', () => {
    const wrapper = mountCard({ progress: null, loading: true, failure: '' })

    expect(wrapper.text()).toContain('profile.progress.title')
    expect(wrapper.text()).toContain('profile.progress.loading')
    expect(wrapper.text()).not.toContain('profile.progress.errorTitle')
  })

  it('shows a new account at level newcomer with every badge rule and zero progress', () => {
    const wrapper = mountCard({ progress: NEW_ACCOUNT, loading: false, failure: '' })
    const text = wrapper.text()

    expect(text).toContain('profile.progress.level:1')
    expect(text).toContain('profile.progress.levels.newcomer')
    expect(text).toContain('profile.progress.totalXp:0')
    expect(text).toContain('profile.progress.toNext:0/50/profile.progress.levels.starter')
    expect(text).not.toContain('profile.progress.topLevel')

    for (const item of NEW_ACCOUNT.badges) {
      expect(text).toContain(`profile.progress.badges.${item.key}.name`)
      expect(text).toContain(`profile.progress.badges.${item.key}.rule`)
    }
    expect(text).toContain('profile.progress.count:0/1')
    expect(text).toContain('profile.progress.count:0/10')
    expect(text).not.toContain('profile.progress.earnedOn')
  })

  it('shows earned badges with their date and unearned ones with their progress', () => {
    const progress: ProgressResponse = {
      xp: 120,
      level: {
        number: 2,
        key: 'starter',
        min_xp: 50,
        next: { number: 3, key: 'regular', min_xp: 150 }
      },
      badges: [
        badge('wallet_ready', 1, true, 1, 1_767_225_600),
        badge('first_sale', 1, false, 0),
        badge('regular_payer', 10, false, 3)
      ]
    }
    const wrapper = mountCard({ progress, loading: false, failure: '' })
    const text = wrapper.text()

    expect(text).toContain('profile.progress.levels.starter')
    expect(text).toContain('profile.progress.totalXp:120')
    expect(text).toContain('profile.progress.toNext:70/100/profile.progress.levels.regular')
    expect(text).toContain('profile.progress.earnedOn:date')
    expect(text).toContain('profile.progress.count:3/10')
    expect(wrapper.find('img').attributes('src')).toBe('/ranks/starter.svg')
    // Badges show in group order: Your account, Your shop, Paying, Selling, Learning.
    const images = wrapper.findAll('li img')
    expect(images).toHaveLength(3)
    expect(images[0]!.attributes('src')).toBe('/badges/wallet-ready.svg')
    expect(images[0]!.classes()).not.toContain('grayscale')
    expect(images[1]!.attributes('src')).toBe('/badges/regular-payer.svg')
    expect(images[1]!.classes()).toContain('grayscale')
    expect(images[2]!.attributes('src')).toBe('/badges/first-sale.svg')
    expect(images[2]!.classes()).toContain('grayscale')
    // Only the earned badge shines.
    expect(wrapper.findAll('li').map(item => item.find('[data-shine]').exists())).toEqual([true, false, false])
    expect(wrapper.find('[role="progressbar"]').attributes('aria-valuenow')).toBe('70')
    expect(wrapper.find('[role="progressbar"]').attributes('aria-valuemax')).toBe('100')
  })

  it('shows only the groups that have badges, in the agreed order', () => {
    const progress: ProgressResponse = {
      ...NEW_ACCOUNT,
      badges: [
        badge('fine_print', 2, false, 1),
        badge('first_sale'),
        badge('wallet_ready'),
        badge('first_payment'),
        badge('open_for_business')
      ]
    }
    const wrapper = mountCard({ progress, loading: false, failure: '' })

    expect(wrapper.findAll('h4').map(heading => heading.text())).toEqual([
      'profile.progress.groups.account',
      'profile.progress.groups.shop',
      'profile.progress.groups.paying',
      'profile.progress.groups.selling',
      'profile.progress.groups.learning'
    ])
    expect(wrapper.findAll('ul').map(list => list.findAll('button').map((button) => {
      const label = button.attributes('aria-label') ?? ''
      return label.split('badges.')[1]!.split('.name')[0]
    }))).toEqual([
      ['wallet_ready'],
      ['open_for_business'],
      ['first_payment'],
      ['first_sale'],
      ['fine_print']
    ])
  })

  it('opens a badge modal with large art, rarity, and share', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    Object.defineProperty(navigator, 'share', { value: undefined, configurable: true })
    const progress: ProgressResponse = {
      xp: 60,
      level: {
        number: 2,
        key: 'starter',
        min_xp: 50,
        next: { number: 3, key: 'regular', min_xp: 150 }
      },
      badges: [
        badge('busy_counter', 10, true, 10, 1_767_225_600),
        badge('first_sale', 1, false, 0)
      ]
    }
    const wrapper = mountCard({ progress, loading: false, failure: '' })

    await wrapper.findAll('button')[0]!.trigger('click')
    const modal = wrapper.find('[data-modal]')
    expect(modal.exists()).toBe(true)
    expect(modal.text()).toContain('profile.progress.badges.busy_counter.name')
    expect(modal.text()).toContain('profile.progress.badges.busy_counter.rule')
    expect(modal.text()).toContain('profile.progress.rarity')
    expect(modal.text()).toContain('profile.progress.rarities.rare')
    expect(modal.text()).toContain('profile.progress.earned')
    const big = modal.find('img')
    expect(big.attributes('src')).toBe('/badges/busy-counter.svg')
    expect(big.attributes('width')).toBe('224')

    const share = modal.findAll('button').find(button => button.text().includes('profile.progress.share'))!
    await share.trigger('click')
    await flushPromises()
    expect(writeText).toHaveBeenCalledWith(
      `profile.progress.shareEarned:profile.progress.badges.busy_counter.name/profile.progress.rarities.rare ${window.location.origin}`
    )
    expect(modal.text()).toContain('profile.progress.shareCopied')

    await modal.findAll('button').find(button => button.text().includes('common.close'))!.trigger('click')
    expect(wrapper.find('[data-modal]').exists()).toBe(false)
  })

  it('disables sharing a badge the account has not earned', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    Object.defineProperty(navigator, 'share', { value: undefined, configurable: true })
    const progress: ProgressResponse = {
      xp: 60,
      level: { number: 2, key: 'starter', min_xp: 50, next: null },
      badges: [badge('first_sale', 1, false, 0)]
    }
    const wrapper = mountCard({ progress, loading: false, failure: '' })

    await wrapper.findAll('button')[0]!.trigger('click')
    const modal = wrapper.find('[data-modal]')
    const share = modal.findAll('button').find(button => button.text().includes('profile.progress.share'))!

    expect(share.attributes('disabled')).toBeDefined()
    await share.trigger('click')
    await flushPromises()
    expect(writeText).not.toHaveBeenCalled()
  })

  it('links an unearned badge to where it is earned, and an earned one nowhere', async () => {
    const progress: ProgressResponse = {
      ...NEW_ACCOUNT,
      badges: [
        badge('fine_print', 2, false, 1),
        badge('allowance_set', 1, true, 1, 1_767_225_600),
        badge('early_adopter')
      ]
    }
    const wrapper = mountCard({ progress, loading: false, failure: '' })
    const card = (key: string) => wrapper.findAll('button').find(button =>
      (button.attributes('aria-label') ?? '').includes(`badges.${key}.name`)
    )!
    const links = () => wrapper.find('[data-modal]').findAll('button[to]')

    await card('fine_print').trigger('click')
    expect(links().map(link => link.attributes('to'))).toEqual(['/terms', '/privacy'])
    // Only an earned badge has an NFT to claim.
    expect(wrapper.find('[data-nft]').exists()).toBe(false)
    await links()[0]!.trigger('click')
    expect(wrapper.find('[data-modal]').exists()).toBe(false)

    await card('allowance_set').trigger('click')
    expect(links()).toHaveLength(0)
    expect(wrapper.find('[data-nft]').attributes('data-nft')).toBe('allowance_set')
    await card('early_adopter').trigger('click')
    expect(links()).toHaveLength(0)
  })

  it('shows the top level state at legend', () => {
    const progress: ProgressResponse = {
      xp: 1300,
      level: { number: 7, key: 'legend', min_xp: 1200, next: null },
      badges: []
    }
    const wrapper = mountCard({ progress, loading: false, failure: '' })
    const text = wrapper.text()

    expect(text).toContain('profile.progress.levels.legend')
    expect(text).toContain('profile.progress.topLevel')
    expect(text).not.toContain('profile.progress.toNext')
  })

  it('shows the error with a retry that asks for a fresh read', async () => {
    const wrapper = mountCard({ progress: null, loading: false, failure: 'Could not load your progress.' })

    expect(wrapper.text()).toContain('profile.progress.errorTitle')
    expect(wrapper.text()).toContain('Could not load your progress.')
    const retry = wrapper.find('button')
    expect(retry.text()).toBe('profile.progress.retry')
    await retry.trigger('click')
    expect(wrapper.emitted('retry')).toHaveLength(1)
  })
})
