import { kidsModeOn } from '~/utils/kidsMode'

/** Without kids mode there is nothing under /kids to see. */
export default defineNuxtRouteMiddleware(() => {
  if (!kidsModeOn()) return navigateTo('/', { replace: true })
})
