.pragma library

function smoothScrollBy(listView, anim, delta) {
    const minX = listView.originX - listView.leftMargin
    const maxX = Math.max(
        minX,
        listView.originX + listView.contentWidth + listView.rightMargin - listView.width
    )
    const target = Math.max(minX, Math.min(maxX, listView.contentX + delta))
    anim.stop()
    anim.from = listView.contentX
    anim.to = target
    anim.start()
}
