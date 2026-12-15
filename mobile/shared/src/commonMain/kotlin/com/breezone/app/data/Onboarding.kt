package com.breezone.app.data

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * What the app showed once on this phone to take it in hand: the welcome before the first server,
 * the tips of the home. The news of each server are kept by the server, for the account.
 */
class Onboarding(private val store: SecureStore) {
    private val _welcomed = MutableStateFlow(store.get(WELCOME_KEY) != null)
    private val _tipsSeen = MutableStateFlow(store.get(TIPS_KEY) != null)

    val welcomed: StateFlow<Boolean> = _welcomed.asStateFlow()
    val tipsSeen: StateFlow<Boolean> = _tipsSeen.asStateFlow()

    fun welcome() {
        _welcomed.value = true
        store.set(WELCOME_KEY, "1")
    }

    fun tipsDone() {
        _tipsSeen.value = true
        store.set(TIPS_KEY, "1")
    }

    private companion object {
        const val WELCOME_KEY = "onboarding.welcome"
        const val TIPS_KEY = "onboarding.tips"
    }
}
