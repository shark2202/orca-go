// Package project manages project definitions (CRUD, JSON file store).
// A project is the organizing unit: each project holds terminal sessions
// and browser instances, isolated by working directory and Chrome user-data-dir.
package project

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"sync"
	"time"

	"github.com/orca/go-orca/internal/paths"
)

// Project is one named workspace with its own terminals + browsers.
type Project struct {
	Name      string    `json:"name"`
	Cwd       string    `json:"cwd"`
	Headless  bool      `json:"headless"`
	CreatedAt time.Time `json:"createdAt"`
}

// Store persists projects to $GO_ORCA_HOME/projects.json.
type Store struct {
	mu       sync.Mutex
	file     string
	projects map[string]*Project
}

func NewStore() *Store {
	s := &Store{
		file:     filepath.Join(paths.Home(), "projects.json"),
		projects: make(map[string]*Project),
	}
	s.load()
	return s
}

func (s *Store) load() {
	data, err := os.ReadFile(s.file)
	if err != nil {
		return
	}
	var list []*Project
	if json.Unmarshal(data, &list) == nil {
		for _, p := range list {
			s.projects[p.Name] = p
		}
	}
}

func (s *Store) save() {
	list := make([]*Project, 0, len(s.projects))
	for _, p := range s.projects {
		list = append(list, p)
	}
	data, _ := json.MarshalIndent(list, "", "  ")
	os.WriteFile(s.file, data, 0o644)
}

func (s *Store) Create(name, cwd string, headless bool) (*Project, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if _, ok := s.projects[name]; ok {
		return nil, fmt.Errorf("project already exists: %s", name)
	}
	p := &Project{Name: name, Cwd: cwd, Headless: headless, CreatedAt: time.Now()}
	s.projects[name] = p
	s.save()
	return p, nil
}

func (s *Store) List() []*Project {
	s.mu.Lock()
	defer s.mu.Unlock()
	list := make([]*Project, 0, len(s.projects))
	for _, p := range s.projects {
		list = append(list, p)
	}
	return list
}

func (s *Store) Get(name string) (*Project, bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	p, ok := s.projects[name]
	return p, ok
}

func (s *Store) Update(name, cwd string, headless bool) (*Project, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	p, ok := s.projects[name]
	if !ok {
		return nil, fmt.Errorf("project not found: %s", name)
	}
	p.Cwd = cwd
	p.Headless = headless
	s.save()
	return p, nil
}

func (s *Store) Delete(name string) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	if _, ok := s.projects[name]; !ok {
		return fmt.Errorf("project not found: %s", name)
	}
	delete(s.projects, name)
	s.save()
	return nil
}
