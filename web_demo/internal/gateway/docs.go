package gateway

import (
	"errors"
	"io/fs"
	"net/http"
	"os"
	"path"
	"strings"
)

const currentDocs = "/opt/feam/docs/current/site"

func (g *Gateway) documentation(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodGet && r.Method != http.MethodHead {
		w.Header().Set("Allow", "GET, HEAD")
		http.Error(w, "method not allowed", http.StatusMethodNotAllowed)
		return
	}
	name := strings.TrimSuffix(strings.TrimPrefix(r.URL.Path, "/docs"), "/")
	name = strings.TrimPrefix(name, "/")
	if r.URL.RawPath != "" || strings.Contains(r.URL.Path, "//") || strings.ContainsAny(name, "\\\x00") || (name != "" && !fs.ValidPath(name)) {
		http.Error(w, "invalid documentation path", http.StatusBadRequest)
		return
	}
	if name == "" {
		name = "."
	}
	root, err := os.OpenRoot(g.docsDir)
	if err != nil {
		http.Error(w, "Documentation is unavailable", http.StatusServiceUnavailable)
		return
	}
	defer root.Close()
	info, err := root.Stat(name)
	if err == nil && info.IsDir() {
		if !strings.HasSuffix(r.URL.Path, "/") {
			dest := *r.URL
			dest.Path += "/"
			http.Redirect(w, r, dest.RequestURI(), http.StatusPermanentRedirect)
			return
		}
		name = path.Join(name, "index.html")
	} else if strings.HasSuffix(r.URL.Path, "/") {
		http.NotFound(w, r)
		return
	}
	file, err := root.Open(name)
	if err != nil {
		if errors.Is(err, fs.ErrNotExist) {
			http.NotFound(w, r)
		} else {
			http.Error(w, "Documentation is unavailable", http.StatusServiceUnavailable)
		}
		return
	}
	defer file.Close()
	info, err = file.Stat()
	if err != nil || !info.Mode().IsRegular() {
		http.NotFound(w, r)
		return
	}
	w.Header().Set("Content-Security-Policy", "default-src 'self'; script-src 'self'; worker-src 'self' blob:; connect-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; frame-ancestors 'none'; form-action 'self'; base-uri 'none'")
	http.ServeContent(w, r, name, info.ModTime(), file)
}
