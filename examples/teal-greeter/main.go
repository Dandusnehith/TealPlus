package main

import (
	"fmt"
	"os"
	"strings"
)

func greeting(arguments []string) string {
	name := strings.TrimSpace(strings.Join(arguments, " "))
	if name == "" {
		name = "developer"
	}
	return fmt.Sprintf("Welcome, %s!", name)
}

func main() {
	fmt.Println(greeting(os.Args[1:]))
}
