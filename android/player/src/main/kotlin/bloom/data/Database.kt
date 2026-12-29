package bloom.data

import android.content.Context
import android.database.Cursor
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper

class Database(context: Context) : SQLiteOpenHelper(context, "bloom.db", null, 3) {
    init {
        setWriteAheadLoggingEnabled(true)
    }

    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL(
            """CREATE TABLE play (
                n INTEGER PRIMARY KEY, account TEXT NOT NULL, song TEXT NOT NULL, title TEXT NOT NULL,
                artist TEXT, artistId TEXT, album TEXT, albumId TEXT, cover TEXT,
                started INTEGER NOT NULL, listened INTEGER NOT NULL, sent INTEGER NOT NULL DEFAULT 0)""",
        )
        addSignals(db)
        addBackup(db)
        db.execSQL("CREATE INDEX play_when ON play(account, started)")
        db.execSQL(
            """CREATE TABLE download (
                account TEXT NOT NULL, song TEXT NOT NULL, file TEXT, bytes INTEGER NOT NULL DEFAULT 0,
                failed INTEGER NOT NULL DEFAULT 0, PRIMARY KEY(account, song)) WITHOUT ROWID""",
        )
        db.execSQL(
            """CREATE TABLE download_list (
                account TEXT NOT NULL, list TEXT NOT NULL, song TEXT NOT NULL, position INTEGER NOT NULL,
                PRIMARY KEY(account, list, song)) WITHOUT ROWID""",
        )
        db.execSQL("CREATE INDEX download_list_song ON download_list(account, song)")
    }

    override fun onUpgrade(db: SQLiteDatabase, from: Int, to: Int) {
        if (from < 2) addSignals(db)
        if (from < 3) addBackup(db)
    }

    /** Whether the server has a copy. */
    private fun addBackup(db: SQLiteDatabase) = db.execSQL("ALTER TABLE play ADD COLUMN saved INTEGER NOT NULL DEFAULT 0")

    /** What was done with each song, to learn what to suggest. */
    private fun addSignals(db: SQLiteDatabase) = listOf("length", "came", "ended", "again").forEach {
        db.execSQL("ALTER TABLE play ADD COLUMN $it INTEGER NOT NULL DEFAULT 0")
    }
}

inline fun <T> SQLiteDatabase.rows(sql: String, vararg args: Any, read: (Cursor) -> T): List<T> =
    rawQuery(sql, args.map(Any::toString).toTypedArray()).use { cursor ->
        buildList(cursor.count) { while (cursor.moveToNext()) add(read(cursor)) }
    }

inline fun SQLiteDatabase.transaction(work: SQLiteDatabase.() -> Unit) {
    beginTransactionNonExclusive()
    try {
        work()
        setTransactionSuccessful()
    } finally {
        endTransaction()
    }
}
