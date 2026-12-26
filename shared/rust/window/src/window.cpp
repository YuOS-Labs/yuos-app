// The frame around an App's Web page. `lib.rs` answers what the page asks.

#include <QApplication>
#include <QBuffer>
#include <QClipboard>
#include <QCloseEvent>
#include <QDir>
#include <QDropEvent>
#include <QFile>
#include <QHash>
#include <QIcon>
#include <QJsonArray>
#include <QJsonDocument>
#include <QMainWindow>
#include <QMimeData>
#include <QMimeDatabase>
#include <QPalette>
#include <QPointer>
#include <QSettings>
#include <QUrl>
#include <QWebEnginePage>
#include <QWebEngineProfile>
#include <QWebEngineSettings>
#include <QWebEngineUrlRequestJob>
#include <QWebEngineUrlScheme>
#include <QWebEngineUrlSchemeHandler>
#include <QWebEngineView>
#include <QWindow>

extern "C" {
struct Spec {
    const char *program, *name, *id, *page, *client, *settings;
    int width, height, min_width, min_height;
};
using Call = void (*)(quint64 id, const char *name, const char *args);
}

namespace {

constexpr auto kScheme = "yuos-app-page";

// The page, which takes files that are dropped on it by their paths.
class View final : public QWebEngineView {
public:
    using QWebEngineView::QWebEngineView;

    void tell(const QString &what, const QJsonValue &value) {
        const QByteArray said = QJsonDocument(QJsonArray{what, value}).toJson(QJsonDocument::Compact);
        page()->runJavaScript("YuOsApp.window.hear(..." + QString::fromUtf8(said) + ")");
    }

protected:
    void dragEnterEvent(QDragEnterEvent *event) override {
        if (event->mimeData()->hasUrls()) event->acceptProposedAction();
        else QWebEngineView::dragEnterEvent(event);
    }
    void dragMoveEvent(QDragMoveEvent *event) override {
        if (event->mimeData()->hasUrls()) event->acceptProposedAction();
        else QWebEngineView::dragMoveEvent(event);
    }
    void dropEvent(QDropEvent *event) override {
        QJsonArray files;
        for (const QUrl &url : event->mimeData()->urls())
            if (url.isLocalFile()) files.append(url.toLocalFile());
        if (files.isEmpty()) return QWebEngineView::dropEvent(event);
        event->acceptProposedAction();
        tell("open", files);
    }
};

class Window final : public QMainWindow {
public:
    Window(QWebEngineProfile *profile, const Spec &spec)
        : m_settings(QString::fromUtf8(spec.settings), QSettings::IniFormat), m_view(new View(this)) {
        setWindowFlag(Qt::FramelessWindowHint);
        setMinimumSize(spec.min_width, spec.min_height);
        resize(m_settings.value("size", QSize(spec.width, spec.height)).toSize());
        if (m_settings.value("maximized").toBool()) setWindowState(Qt::WindowMaximized);
        auto *page = new QWebEnginePage(profile, m_view);
        const bool dark = palette().color(QPalette::Window).lightness() < 128;
        page->setBackgroundColor(dark ? QColor("#111112") : QColor("#f3f3f2"));
        page->settings()->setAttribute(QWebEngineSettings::JavascriptCanAccessClipboard, true);
        connect(page, &QWebEnginePage::titleChanged, this, &QWidget::setWindowTitle);
        m_view->setPage(page);
        m_view->setContextMenuPolicy(Qt::NoContextMenu);
        setCentralWidget(m_view);
        m_view->load(QUrl(QString("%1://app/index.html").arg(kScheme)));
    }

    View *view() const { return m_view; }

    void act(const QString &action) {
        if (action == "move") windowHandle()->startSystemMove();
        else if (action == "minimize") showMinimized();
        else if (action == "maximize") isMaximized() ? showNormal() : showMaximized();
        else if (action == "fullscreen") isFullScreen() ? showNormal() : showFullScreen();
        else if (action == "close") close();
    }

    void open(const QJsonArray &files, const QByteArray &token) {
        if (!token.isEmpty()) qputenv("XDG_ACTIVATION_TOKEN", token);
        if (isMinimized()) setWindowState(windowState() & ~Qt::WindowMinimized);
        show();
        windowHandle()->requestActivate();
        if (!files.isEmpty()) m_view->tell("open", files);
    }

protected:
    void closeEvent(QCloseEvent *event) override {
        m_settings.setValue("maximized", isMaximized());
        if (!isMaximized() && !isFullScreen()) m_settings.setValue("size", size());
        QMainWindow::closeEvent(event);
    }

private:
    QSettings m_settings;
    View *m_view;
};

QPointer<Window> window;

// Serves the page's files and the owner's, and passes on what the page asks under `/call/`.
class Pages final : public QWebEngineUrlSchemeHandler {
public:
    Pages(const Spec &spec, Call call, QObject *parent)
        : QWebEngineUrlSchemeHandler(parent), m_page(spec.page), m_client(spec.client), m_call(call) {}

    void requestStarted(QWebEngineUrlRequestJob *job) override {
        const QUrl url = job->requestUrl();
        const QString path = QDir::cleanPath(url.path(QUrl::FullyDecoded)).mid(1);
        if (path.startsWith("call/window.frame.")) {
            answer(job, "application/json", "{}");
            window->act(path.mid(18));
        } else if (path.startsWith("call/")) {
            m_jobs.insert(++m_count, job);
            m_call(m_count, path.mid(5).toUtf8().constData(),
                   QByteArray::fromPercentEncoding(url.query(QUrl::FullyEncoded).toUtf8()).constData());
        } else if (path == "shared/client.js") {
            answer(job, "text/javascript", m_client);
        } else if (path.startsWith("..")) {
            job->fail(QWebEngineUrlRequestJob::UrlNotFound);
        } else {
            file(job, path.startsWith("file/") ? path.mid(4) : m_page + "/" + path);
        }
    }

    void reply(quint64 id, const QByteArray &type, const QByteArray &payload) {
        if (const auto job = m_jobs.take(id)) answer(job, type, payload);
    }

private:
    static void answer(QWebEngineUrlRequestJob *job, const QByteArray &type, const QByteArray &body) {
        auto *buffer = new QBuffer(job);
        buffer->setData(body);
        job->reply(type, buffer);
    }

    static void file(QWebEngineUrlRequestJob *job, const QString &path) {
        auto *file = new QFile(path, job);
        if (!file->open(QIODevice::ReadOnly)) return job->fail(QWebEngineUrlRequestJob::UrlNotFound);
        job->reply(QMimeDatabase().mimeTypeForFile(path).name().toUtf8(), file);
    }

    QString m_page;
    QByteArray m_client;
    Call m_call;
    QHash<quint64, QPointer<QWebEngineUrlRequestJob>> m_jobs;
    quint64 m_count = 0;
};

QPointer<Pages> pages;

} // namespace

// Any thread may call these four.
extern "C" void window_reply(quint64 id, const char *type, const char *payload, size_t size) {
    QMetaObject::invokeMethod(qApp, [id, type = QByteArray(type), payload = QByteArray(payload, qsizetype(size))] {
        if (pages) pages->reply(id, type, payload);
    });
}

extern "C" void window_open(const char *files, const char *token) {
    QMetaObject::invokeMethod(qApp, [files = QByteArray(files), token = QByteArray(token)] {
        if (window) window->open(QJsonDocument::fromJson(files).array(), token);
    });
}

extern "C" void window_tell(const char *what, const char *value) {
    QMetaObject::invokeMethod(qApp, [what = QString::fromUtf8(what), value = "[" + QByteArray(value) + "]"] {
        if (window) window->view()->tell(what, QJsonDocument::fromJson(value).array().at(0));
    });
}

// What keeps a history of the clipboard leaves out what carries this mark.
extern "C" void window_copy_secret(const char *text) {
    QMetaObject::invokeMethod(qApp, [text = QString::fromUtf8(text)] {
        auto *data = new QMimeData;
        data->setText(text);
        data->setData("x-kde-passwordManagerHint", "secret");
        QApplication::clipboard()->setMimeData(data);
    });
}

extern "C" int window_run(const Spec *spec, Call call) {
    QWebEngineUrlScheme scheme(kScheme);
    scheme.setSyntax(QWebEngineUrlScheme::Syntax::Host);
    scheme.setFlags(QWebEngineUrlScheme::SecureScheme | QWebEngineUrlScheme::LocalScheme
                    | QWebEngineUrlScheme::LocalAccessAllowed);
    QWebEngineUrlScheme::registerScheme(scheme);

    int argc = 1;
    QByteArray program(spec->program);
    char *argv[] = {program.data(), nullptr};
    QApplication app(argc, argv);
    QApplication::setApplicationName(QString::fromUtf8(spec->name));
    QApplication::setDesktopFileName(QString::fromUtf8(spec->id));
    QApplication::setWindowIcon(QIcon::fromTheme(QString::fromUtf8(spec->id)));

    QWebEngineProfile profile;
    pages = new Pages(*spec, call, &profile);
    profile.installUrlSchemeHandler(kScheme, pages);
    Window frame(&profile, *spec);
    window = &frame;
    frame.show();
    return QApplication::exec();
}
