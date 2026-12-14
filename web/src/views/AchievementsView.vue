<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { getAchievements, signInAchievements, signOutAchievements, type AchievementsAccount } from '@/api/client'
import { confirm } from '@/lib/confirm'
import Breadcrumbs, { type Crumb } from '@/components/layout/Breadcrumbs.vue'
import Button from '@/components/ui/Button.vue'
import Input from '@/components/ui/Input.vue'
import { ArrowLeft, Trophy } from 'lucide-vue-next'

const { t } = useI18n()
const router = useRouter()

const crumbs = computed<Crumb[]>(() => [{ label: t('tools.achievements') }])
const account = ref<AchievementsAccount | null>(null)
const user = ref('')
const password = ref('')
const busy = ref(false)
const error = ref<string | null>(null)

async function load() {
  try {
    account.value = await getAchievements()
  } catch {
    error.value = t('tools.raLoadFailed')
  }
}

async function signIn() {
  if (!user.value.trim() || !password.value) return
  busy.value = true
  error.value = null
  try {
    account.value = await signInAchievements(user.value.trim(), password.value)
  } catch (e) {
    error.value = (e as Error).message
  } finally {
    password.value = ''
    busy.value = false
  }
}

async function signOut() {
  if (!await confirm({ title: t('tools.raSignOutConfirm'), confirmLabel: t('tools.raSignOut') })) return
  busy.value = true
  try {
    account.value = await signOutAchievements()
  } catch {
    error.value = t('tools.raLoadFailed')
  } finally {
    busy.value = false
  }
}

function goBack() {
  router.push({ name: 'dashboard', params: { tab: 'tools' } })
}

onMounted(load)
</script>

<template>
  <div class="mx-auto max-w-[1600px] p-6 space-y-6">
    <div class="flex items-center gap-3">
      <Button variant="ghost" size="icon" @click="goBack">
        <ArrowLeft class="h-5 w-5" />
      </Button>
      <div class="flex-1 min-w-0">
        <Breadcrumbs :items="crumbs" />
      </div>
    </div>

    <div class="mx-auto w-full max-w-md space-y-5">
      <div class="flex items-center gap-3">
        <div class="flex items-center justify-center h-12 w-12 rounded-xl bg-muted">
          <Trophy class="h-6 w-6 text-accent" />
        </div>
        <h1 class="text-xl font-semibold">{{ $t('tools.achievements') }}</h1>
      </div>
      <p class="text-sm text-muted-foreground">{{ $t('tools.raIntro') }}</p>

      <div v-if="account?.user" class="rounded-xl border border-border bg-card p-5 space-y-3">
        <p class="font-semibold">{{ $t('tools.raSignedIn', { user: account.user }) }}</p>
        <p class="text-sm text-muted-foreground">{{ $t('tools.raWaiting', { n: account.waiting }, account.waiting) }}</p>
        <Button variant="outline" size="sm" :disabled="busy" @click="signOut">{{ $t('tools.raSignOut') }}</Button>
      </div>

      <form v-else-if="account" class="rounded-xl border border-border bg-card p-5 space-y-3" @submit.prevent="signIn">
        <label class="block space-y-1">
          <span class="text-sm font-medium">{{ $t('tools.raUser') }}</span>
          <Input v-model="user" autocomplete="username" />
        </label>
        <label class="block space-y-1">
          <span class="text-sm font-medium">{{ $t('tools.raPassword') }}</span>
          <Input v-model="password" type="password" autocomplete="current-password" />
        </label>
        <Button type="submit" class="w-full" :disabled="busy || !user.trim() || !password">
          {{ busy ? $t('tools.raSigningIn') : $t('tools.raSignIn') }}
        </Button>
        <p class="text-xs text-muted-foreground">{{ $t('tools.raPasswordNote') }}</p>
        <p class="text-xs">
          <a href="https://retroachievements.org/createaccount.php" target="_blank" rel="noopener" class="text-muted-foreground underline hover:text-foreground">{{ $t('tools.raSignUp') }}</a>
        </p>
      </form>

      <p v-if="error" class="text-sm text-destructive">{{ error }}</p>
    </div>
  </div>
</template>
