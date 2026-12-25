package com.ardia.android.browse

import com.ardia.mobile.SettingKey
import com.ardia.mobile.SettingValue
import com.ardia.mobile.Tab
import com.ardia.mobile.TabGroup

object SwipeLine {
    fun <T> frozen(live: List<T>, frozen: List<String>?, id: (T) -> String): List<T> {
        if (frozen == null) return live
        val byId = live.associateBy(id)
        val kept = frozen.mapNotNull { byId[it] }
        val known = kept.map(id).toSet()
        return kept + live.filter { id(it) !in known }
    }

    fun inPlace(tabs: List<Tab>, groups: List<TabGroup>): List<Tab> =
        TabGroupLayout.arranged(tabs.sortedBy { it.position }, groups).map { it.tab }

    fun staysInPlace(values: Map<SettingKey, SettingValue>): Boolean =
        (values[SettingKey.TABS_STAY_IN_PLACE] as? SettingValue.Bool)?.v1 == true
}
